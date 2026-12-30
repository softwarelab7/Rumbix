//! Control desde el teléfono: una página que sirve la misma app en la red de la casa.
//! Está apagado hasta que la persona lo prende, y cada pedido debe traer la clave de la dirección.

use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rumbix::fiesta::Suerte;
use serde_json::{Value, json};
use tiny_http::{Header, Method, Response, Server};

use crate::App;

const PUERTO: u16 = 7373;
static CORRIENDO: AtomicBool = AtomicBool::new(false);

/// Lo único que se puede hacer desde el teléfono. Nada que borre música ni toque archivos.
const PERMITIDAS: &[&str] = &["alternar", "mezclar", "votar", "elegir", "soltar", "loca_ya", "loca_fin", "efecto", "voz", "ajuste", "pedido_si", "a_la_cola", "fila", "fila_quitar", "pedido_no"];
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
    codigo_de(si, &format!("/?k={clave}"))
}

/// Lo mismo, para la página donde los invitados piden canciones.
pub fn datos_pedidos(app: &App) -> Value {
    let (si, clave) = {
        let d = app.dj.lock().unwrap();
        (d.ajustes.pedidos, d.ajustes.clave_pedidos.clone())
    };
    codigo_de(si, &format!("/p?k={clave}"))
}

fn codigo_de(si: bool, camino: &str) -> Value {
    if !si || !CORRIENDO.load(Ordering::Relaxed) {
        return json!({ "prendido": false });
    }
    let Some(ip) = direccion() else { return json!({ "prendido": true, "red": false }) };
    let url = format!("http://{ip}:{PUERTO}{camino}");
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

/// Abre o cierra los pedidos. Al cerrar, el código viejo deja de servir.
pub fn poner_pedidos(app: &App, si: bool) -> Result<(), String> {
    {
        let mut d = app.dj.lock().unwrap();
        if !si || d.ajustes.clave_pedidos.is_empty() {
            // Corta, porque alguien puede tener que escribirla.
            d.ajustes.clave_pedidos = clave_nueva().ok_or("no pude crear la clave")?[..10].to_string();
        }
        d.ajustes.pedidos = si;
        d.guardar_ajustes = true;
    }
    if si { arrancar(app) } else { Ok(()) }
}

pub fn arrancar(app: &App) -> Result<(), String> {
    if CORRIENDO.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    // Si se acaba de apagar, el puerto se demora un momento en quedar libre.
    let abierto = (0..12).find_map(|i| {
        std::thread::sleep(Duration::from_millis(if i == 0 { 0 } else { 250 }));
        Server::http(("0.0.0.0", PUERTO)).ok()
    });
    let s = match abierto.map_or_else(|| Server::http(("0.0.0.0", PUERTO)), Ok) {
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
                let sigue = { let a = &app.dj.lock().unwrap().ajustes; a.control || a.pedidos };
                if !sigue {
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
    // Las letras no son secreto, y la hoja de estilo no puede mandar la clave.
    if let Some(l) = camino.strip_prefix("/letra/") {
        let v: &[u8] = match l {
            "shoulders.woff2" => include_bytes!("../ui/shoulders.woff2"),
            "instrument.woff2" => include_bytes!("../ui/instrument.woff2"),
            _ => &[],
        };
        return responder(r, if v.is_empty() { 404 } else { 200 }, "font/woff2", v.to_vec());
    }
    if camino == "/p" || camino.starts_with("/p/") {
        return invitado(app, r, &camino, &busca, &k);
    }
    let (codigo, tipo, cuerpo) = match (r.method(), camino.as_str()) {
        _ if !vale => (403, "text/html; charset=utf-8", "<meta name=viewport content='width=device-width'><p style='font:18px sans-serif;padding:24px'>Vuelve a escanear el código desde Rumbix.".as_bytes().to_vec()),
        (Method::Get, "/") => (200, "text/html; charset=utf-8", pagina(include_str!("../movil.html"))),
        (Method::Get, "/icono.png") => (200, "image/png", include_bytes!("../icons/icon.png").to_vec()),
        (Method::Get, "/estado") => (200, "application/json", crate::estado_de(app).to_string().into_bytes()),
        (Method::Get, "/biblioteca") => (200, "application/json", crate::biblioteca_de(app).to_string().into_bytes()),
        (Method::Get, "/caratula") => {
            // El teléfono pide por número de fila: así no viajan rutas del computador en la dirección.
            let ruta = campo("n").parse::<usize>().ok().and_then(|n| app.dj.lock().unwrap().biblioteca.get(n).map(|c| c.ruta.clone()));
            let v = ruta.map(|r| crate::caratula_de(app, &r)).unwrap_or_default();
            (if v.is_empty() { 404 } else { 200 }, "image/jpeg", v)
        }
        (Method::Get, "/mini") => {
            let n = campo("n").parse::<usize>().ok();
            let v = n.and_then(|n| app.dj.lock().unwrap().biblioteca.get(n).map(|c| c.a.onda.clone())).unwrap_or_default();
            (200, "application/json", json!(v).to_string().into_bytes())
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
    responder(r, codigo, tipo, cuerpo);
}

fn pagina(p: &str) -> Vec<u8> {
    p.replace("/*ESTILO*/", include_str!("../telefono.css")).into_bytes()
}

fn responder(r: tiny_http::Request, codigo: u16, tipo: &str, cuerpo: Vec<u8>) {
    let n = cuerpo.len();
    let mut s = Response::new(tiny_http::StatusCode(codigo), vec![], Cursor::new(cuerpo), Some(n), None);
    for (a, b) in [("Content-Type", tipo), ("Cache-Control", if tipo == "image/jpeg" || tipo == "font/woff2" { "private, max-age=86400" } else { "no-store" }), ("Referrer-Policy", "no-referrer"), ("X-Content-Type-Options", "nosniff")] {
        s.add_header(Header::from_bytes(a, b).unwrap());
    }
    let _ = r.respond(s);
}

/// Un identificador que no revela en qué carpeta está la canción.
fn seudonimo(ruta: &str) -> String {
    let h = ruta.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

fn llano(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c })
        .collect()
}

/// La página de los invitados. Solo pueden buscar por nombre y pedir: no controlan nada
/// ni ven archivos, carpetas o ajustes.
fn invitado(app: &App, mut r: tiny_http::Request, camino: &str, busca: &str, k: &str) {
    let campo = |n: &str| {
        let v = busca.split('&').find_map(|p| p.strip_prefix(n)?.strip_prefix('=')).unwrap_or("");
        descifrar(v)
    };
    let vale = {
        let d = app.dj.lock().unwrap();
        d.ajustes.pedidos && iguales(k, &d.ajustes.clave_pedidos)
    };
    if !vale {
        let m = "<meta charset=utf-8><meta name=viewport content='width=device-width'><p style='font:18px sans-serif;padding:24px'>Los pedidos están cerrados. Vuelve a escanear el código.";
        return responder(r, 403, "text/html; charset=utf-8", m.as_bytes().to_vec());
    }
    // El aparato lo inventa la página; junto con la dirección evita que uno solo llene la fila.
    let red = r.remote_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let ficha = |c: &rumbix::analisis::Cancion, suerte: &str| json!({
        "id": seudonimo(&c.ruta), "titulo": c.titulo, "artista": c.artista, "suerte": suerte,
    });
    let json_ = "application/json";
    match (r.method(), camino) {
        (Method::Get, "/p") => responder(r, 200, "text/html; charset=utf-8", pagina(include_str!("../pedidos.html"))),
        (Method::Get, "/p/icono.png") => responder(r, 200, "image/png", include_bytes!("../icons/icon.png").to_vec()),
        (Method::Get, "/p/caratula") => {
            let id = campo("id");
            let ruta = app.dj.lock().unwrap().biblioteca.iter().find(|c| seudonimo(&c.ruta) == id).map(|c| c.ruta.clone());
            let v = ruta.map(|r| crate::caratula_de(app, &r)).unwrap_or_default();
            responder(r, if v.is_empty() { 404 } else { 200 }, "image/jpeg", v)
        }
        (Method::Get, "/p/buscar") => {
            let q = llano(&campo("q"));
            let palabras: Vec<&str> = q.split_whitespace().take(6).collect();
            let v: Vec<Value> = {
                let d = app.dj.lock().unwrap();
                let hay = |c: &rumbix::analisis::Cancion| {
                    let t = llano(&format!("{} {} {}", c.titulo, c.artista, rumbix::genero::de(c, &d.ajustes.generos)));
                    palabras.iter().all(|p| t.contains(p))
                };
                let mut v: Vec<&rumbix::analisis::Cancion> = vec![];
                // Sin escribir nada: las que más han prendido la pista y no han sonado hoy.
                if palabras.is_empty() {
                    let mut todas: Vec<_> = d.biblioteca.iter().filter(|c| c.falla.is_none() && d.es_de_hoy(&c.ruta) && !d.noche.sonaron.contains_key(&c.ruta)).map(|c| c.as_ref()).collect();
                    let voto = |c: &rumbix::analisis::Cancion| { let v = d.votos(&c.ruta); v.prende as i32 - v.enfria as i32 };
                    todas.sort_by(|a, b| voto(b).cmp(&voto(a)).then(b.a.energia.total_cmp(&a.a.energia)));
                    for c in todas {
                        if v.len() < 12 && !v.iter().any(|x| rumbix::sugerir::misma(x, c)) {
                            v.push(c);
                        }
                    }
                }
                for c in d.biblioteca.iter().filter(|c| !palabras.is_empty() && c.falla.is_none() && d.es_de_hoy(&c.ruta) && hay(c)) {
                    if v.len() < 25 && !v.iter().any(|x| rumbix::sugerir::misma(x, c)) {
                        v.push(c);
                    }
                }
                v.into_iter().map(|c| ficha(c, if d.noche.sonaron.contains_key(&c.ruta) { "ya" } else { "" })).collect()
            };
            responder(r, 200, json_, json!(v).to_string().into_bytes())
        }
        (Method::Get, "/p/estado") => {
            let yo = format!("{red} {}", campo("yo"));
            let e = {
                let mut d = app.dj.lock().unwrap();
                let (viene, resta) = (d.que_viene(8), d.extra.resta);
                let suyos: Vec<Value> = d.extra.pedidos.iter().rev().filter(|p| p.votos.contains(&yo)).take(12).filter_map(|p| {
                    let s = match p.suerte { Suerte::Espera => "espera", Suerte::Aceptada => "viene", Suerte::Sono => "sono", Suerte::No => "no" };
                    let mut v = d.buscar(&p.ruta).map(|c| ficha(c, s))?;
                    // Cuántas faltan para la suya y en cuántos segundos, más o menos.
                    if let Some(k) = viene.iter().position(|r| *r == p.ruta).filter(|_| p.suerte == Suerte::Aceptada) {
                        v["puesto"] = json!(k + 1);
                        v["falta"] = json!((resta + viene[..k].iter().map(|r| d.aporta(r)).sum::<f64>()) as i64);
                    }
                    Some(v)
                }).collect();
                json!({ "suena": d.sonando.as_ref().map(|c| ficha(c, "")), "loca": d.loca.is_some(), "suyos": suyos })
            };
            responder(r, 200, json_, e.to_string().into_bytes())
        }
        (Method::Post, "/p/pedir") => {
            let mut t = String::new();
            let _ = r.as_reader().take(1024).read_to_string(&mut t);
            let v: Value = serde_json::from_str(&t).unwrap_or_default();
            let yo: String = v["yo"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
            let res = {
                let mut d = app.dj.lock().unwrap();
                let id = v["id"].as_str().unwrap_or_default();
                let ruta = d.biblioteca.iter().find(|c| seudonimo(&c.ruta) == id).map(|c| c.ruta.clone());
                // Con la misma dirección se aceptan varios teléfonos, pero no una lluvia.
                let de_red = d.extra.pedidos.iter().filter(|p| p.suerte == Suerte::Espera && p.votos[0].starts_with(&format!("{red} "))).count();
                match ruta {
                    _ if de_red >= 6 => Err("Ya tienes varios pedidos esperando. Dale chance al DJ.".to_string()),
                    Some(ruta) => d.pedir(&ruta, v["quien"].as_str().unwrap_or_default(), &format!("{red} {yo}")).map(|_| ()),
                    None => Err("Esa canción ya no está.".into()),
                }
            };
            match res {
                Ok(()) => responder(r, 200, json_, b"{}".to_vec()),
                Err(e) => responder(r, 409, json_, json!({ "error": e }).to_string().into_bytes()),
            }
        }
        _ => responder(r, 404, "text/plain", vec![]),
    }
}

/// Deshace el `%20` y compañía de una dirección.
fn descifrar(s: &str) -> String {
    let b = s.as_bytes();
    let (mut v, mut i) = (vec![], 0);
    while i < b.len() && v.len() < 200 {
        let hex = |x: u8| (x as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(x), Some(y)) => {
                v.push((x * 16 + y) as u8);
                i += 2;
            }
            (b'+', ..) => v.push(b' '),
            (c, ..) => v.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&v).into_owned()
}
