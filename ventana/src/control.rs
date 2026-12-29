//! Control desde el teléfono: una página que sirve la misma app en la red de la casa.
//! Está apagado hasta que la persona lo prende, y cada pedido debe traer la clave de la dirección.

use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tiny_http::{Header, Method, Response, Server};

use crate::App;

const PUERTO: u16 = 7373;
static CORRIENDO: AtomicBool = AtomicBool::new(false);

/// Lo único que se puede hacer desde el teléfono. Nada que borre música ni toque archivos.
const PERMITIDAS: &[&str] = &["alternar", "mezclar", "votar", "elegir", "soltar", "loca_ya", "loca_fin", "efecto", "voz", "ajuste"];
const AJUSTES: &[&str] = &["volumen", "rumbo", "automatico", "anima"];

fn clave_nueva() -> Option<String> {
    let mut b = [0u8; 12];
    std::fs::File::open("/dev/urandom").ok()?.read_exact(&mut b).ok()?;
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Dirección del computador en la red local. Se prefiere el wifi, y se saltan las redes de máquinas virtuales.
fn direccion() -> Option<String> {
    let mut v: Vec<(u8, String)> = if_addrs::get_if_addrs()
        .ok()?
        .into_iter()
        .filter_map(|i| match i.addr.ip() {
            std::net::IpAddr::V4(ip) if ip.is_private() => {
                let n = i.name.as_str();
                if ["virbr", "docker", "br-", "veth", "podman", "tun", "tailscale", "wg"].iter().any(|x| n.starts_with(x)) {
                    return None;
                }
                Some((if n.starts_with("wl") { 0 } else { 1 }, ip.to_string()))
            }
            _ => None,
        })
        .collect();
    v.sort();
    v.into_iter().next().map(|x| x.1)
}

/// Lo que muestra la ventana: dirección y código para escanear.
pub fn datos(app: &App) -> Value {
    let (si, clave) = {
        let d = app.dj.lock().unwrap();
        (d.ajustes.control, d.ajustes.clave.clone())
    };
    if !si || !CORRIENDO.load(Ordering::Relaxed) {
        return json!({ "prendido": false });
    }
    let Some(ip) = direccion() else { return json!({ "prendido": true, "red": false }) };
    let url = format!("http://{ip}:{PUERTO}/?k={clave}");
    let codigo = qrcode::QrCode::new(&url).ok();
    let (lado, puntos) = codigo.map_or((0, String::new()), |c| {
        (c.width(), c.to_colors().iter().map(|x| if *x == qrcode::Color::Dark { '1' } else { '0' }).collect())
    });
    json!({ "prendido": true, "red": true, "url": url, "lado": lado, "puntos": puntos })
}

/// Prende o apaga. Al apagar cambia la clave: los teléfonos que ya la tenían quedan por fuera.
pub fn poner(app: &App, si: bool) -> Result<(), String> {
    {
        let mut d = app.dj.lock().unwrap();
        if !si || d.ajustes.clave.is_empty() {
            d.ajustes.clave = clave_nueva().ok_or("no pude crear la clave")?;
        }
        d.ajustes.control = si;
        d.guardar_ajustes = true;
    }
    if si { arrancar(app) } else { Ok(()) }
}

pub fn arrancar(app: &App) -> Result<(), String> {
    if CORRIENDO.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let s = match Server::http(("0.0.0.0", PUERTO)) {
        Ok(s) => std::sync::Arc::new(s),
        Err(e) => {
            CORRIENDO.store(false, Ordering::SeqCst);
            return Err(format!("No pude abrir el control del teléfono: {e}"));
        }
    };
    for _ in 0..4 {
        let (s, app) = (s.clone(), app.clone());
        std::thread::spawn(move || {
            loop {
                match s.recv_timeout(Duration::from_secs(1)) {
                    Ok(Some(r)) => atender(&app, r),
                    Ok(None) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
                // Apagado: se cierra el puerto de verdad.
                if !app.dj.lock().unwrap().ajustes.control {
                    CORRIENDO.store(false, Ordering::SeqCst);
                    return;
                }
            }
        });
    }
    Ok(())
}

fn iguales(a: &str, b: &str) -> bool {
    a.len() == b.len() && !a.is_empty() && a.bytes().zip(b.bytes()).fold(0, |m, (x, y)| m | (x ^ y)) == 0
}

fn atender(app: &App, mut r: tiny_http::Request) {
    let (camino, busca) = {
        let u = r.url();
        let (a, b) = u.split_once('?').unwrap_or((u, ""));
        (a.to_string(), b.to_string())
    };
    let campo = |n: &str| busca.split('&').find_map(|p| p.strip_prefix(n)?.strip_prefix('=')).unwrap_or("").to_string();
    let k = r
        .headers()
        .iter()
        .find(|h| h.field.equiv("X-Rumbix"))
        .map_or_else(|| campo("k"), |h| h.value.to_string());
    let (si, clave) = {
        let d = app.dj.lock().unwrap();
        (d.ajustes.control, d.ajustes.clave.clone())
    };
    let vale = si && iguales(&k, &clave);
    let (codigo, tipo, cuerpo) = match (r.method(), camino.as_str()) {
        _ if !vale => (403, "text/html; charset=utf-8", "<meta name=viewport content='width=device-width'><p style='font:18px sans-serif;padding:24px'>Vuelve a escanear el código desde Rumbix.".as_bytes().to_vec()),
        (Method::Get, "/") => (200, "text/html; charset=utf-8", include_bytes!("../movil.html").to_vec()),
        (Method::Get, "/icono.png") => (200, "image/png", include_bytes!("../icons/icon.png").to_vec()),
        (Method::Get, "/estado") => (200, "application/json", crate::estado_de(app).to_string().into_bytes()),
        (Method::Get, "/biblioteca") => (200, "application/json", crate::biblioteca_de(app).to_string().into_bytes()),
        (Method::Get, "/caratula") => {
            // El teléfono pide por número de fila: así no viajan rutas del computador en la dirección.
            let ruta = campo("n").parse::<usize>().ok().and_then(|n| app.dj.lock().unwrap().biblioteca.get(n).map(|c| c.ruta.clone()));
            let v = ruta.map(|r| crate::caratula_de(app, &r)).unwrap_or_default();
            (if v.is_empty() { 404 } else { 200 }, "image/jpeg", v)
        }
        (Method::Post, "/orden") => {
            let mut t = String::new();
            let _ = r.as_reader().take(4096).read_to_string(&mut t);
            let v: Value = serde_json::from_str(&t).unwrap_or_default();
            let que = v["que"].as_str().unwrap_or_default().to_string();
            let a = v["a"].clone();
            let bien = PERMITIDAS.contains(&que.as_str())
                && (que != "ajuste" || a["clave"].as_str().is_some_and(|c| AJUSTES.contains(&c)));
            let res = if bien { crate::ordenar(app, &que, a) } else { Err("eso no se puede desde el teléfono".into()) };
            match res {
                Ok(()) => (200, "application/json", b"{}".to_vec()),
                Err(e) => (400, "application/json", json!({ "error": e }).to_string().into_bytes()),
            }
        }
        _ => (404, "text/plain", vec![]),
    };
    let n = cuerpo.len();
    let mut s = Response::new(tiny_http::StatusCode(codigo), vec![], Cursor::new(cuerpo), Some(n), None);
    for (a, b) in [("Content-Type", tipo), ("Cache-Control", if tipo == "image/jpeg" { "private, max-age=86400" } else { "no-store" }), ("Referrer-Policy", "no-referrer"), ("X-Content-Type-Options", "nosniff")] {
        s.add_header(Header::from_bytes(a, b).unwrap());
    }
    let _ = r.respond(s);
}
