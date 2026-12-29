//! Ventana de Rumbix en Tauri. La pantalla (carpeta `ui`) solo pinta y manda órdenes:
//! todo lo que decide y suena sigue en el motor de Rust.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Local;
mod control;

use rumbix::analisis::Cancion;
use rumbix::audio::EXTENSIONES;
use rumbix::dj::{self, Dj};
use rumbix::genero;
use rumbix::motor::{self, Motor};
use rumbix::sugerir::{self, Rumbo};
use serde_json::{Value, json};
use tauri::{DragDropEvent, State, WindowEvent};

/// Puntos por segundo de la onda detallada. En una mezcla de una hora se usa la mitad.
const ONDA_HZ: u32 = 200;

fn base64(v: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(v.len().div_ceil(3) * 4);
    for c in v.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { L[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

#[derive(Clone)]
pub struct App {
    dj: Arc<Mutex<Dj>>,
    motor: Arc<Mutex<Motor>>,
    /// Se abrió desde el paquete de Fedora. Se mira al arrancar: después de actualizar ya no se sabe.
    instalado: bool,
}

fn ficha(c: &Cancion, d: &Dj) -> Value {
    let v = d.votos(&c.ruta);
    json!({
        "ruta": c.ruta, "titulo": c.titulo, "artista": c.artista, "duracion": c.duracion,
        "bpm": c.a.bpm, "camelot": c.a.tonalidad.camelot(), "tono": c.a.tonalidad.nombre(),
        "num": c.a.tonalidad.numero(), "menor": c.a.tonalidad.menor,
        "genero": genero::de(c, &d.ajustes.generos), "energia": c.a.energia, "prende": v.prende, "enfria": v.enfria,
    })
}

#[tauri::command]
fn biblioteca(app: State<App>) -> Value {
    biblioteca_de(&app)
}

fn biblioteca_de(app: &App) -> Value {
    let d = app.dj.lock().unwrap();
    json!({ "rev": d.revision, "canciones": d.biblioteca.iter().map(|c| ficha(c, &d)).collect::<Vec<_>>() })
}

/// Lo que cambia todo el tiempo. La pantalla lo pide varias veces por segundo.
#[tauri::command]
fn estado(app: State<App>) -> Value {
    estado_de(&app)
}

fn estado_de(app: &App) -> Value {
    let mut d = app.dj.lock().unwrap();
    let ahora = Local::now();
    let mut sug: Vec<Value> = d
        .sugerencias
        .iter()
        .map(|s| json!({ "ruta": s.ruta, "puntos": s.puntos.min(100.0), "motivo": s.motivo }))
        .collect();
    // Lo elegido a mano o de la lista loca va primero aunque no esté entre las tres mejores.
    if let Some((r, _)) = &d.siguiente
        && !d.sugerencias.iter().any(|s| s.ruta == *r)
        && let Some(c) = d.buscar(r)
    {
        let (p, m) = match &d.sonando {
            Some(a) => sugerir::puntuar_con_pista(a, c, d.rumbo(), d.votos(r)),
            None => (0.0, "para empezar".into()),
        };
        sug.insert(0, json!({ "ruta": r, "puntos": p.min(100.0), "motivo": m }));
    }
    let viene = d.que_viene(8);
    let a = &d.ajustes;
    let fijo = json!({
        "rev": d.revision,
        "sonando": d.sonando.as_ref().map(|c| &c.ruta),
        "manual": d.siguiente.as_ref().is_some_and(|s| s.1),
        "siguiente": d.siguiente.as_ref().map(|s| &s.0),
        "sugerencias": sug,
        "mezclarYa": d.mezclar_ya,
        "yaSonaron": d.noche.sonaron.keys().collect::<Vec<_>>(),
        "viene": viene,
        "fila": d.fila,
        "antes": d.sonaron_antes(3),
        "voto": d.voto,
        "avisos": d.avisos,
        "progreso": [d.progreso.hechas, d.progreso.total],
        "cola": d.loca.as_ref().map(|l| l.faltan.iter().take(6).collect::<Vec<_>>()),
        "quedanLoca": d.loca.as_ref().map(|l| l.faltan.len()),
        "voces": a.voces.iter().map(|v| &v.nombre).collect::<Vec<_>>(),
        "loca": d.loca.as_ref().map(|l| (l.fin - ahora).num_seconds()),
        "proximaLoca": d.proxima_loca.map(|t| (t - ahora).num_seconds()),
        "hayPrendidas": !d.mas_prendidas(1).is_empty(),
        "ajustes": {
            "automatico": a.automatico, "mezcla": a.mezcla, "volumen": a.volumen, "rumbo": a.rumbo,
            "programada": a.loca.programada, "hora": a.loca.hora, "minuto": a.loca.minuto,
            "dura": a.loca.dura_min, "corte": a.loca.corte, "lista": a.loca.lista, "anima": a.loca.anima,
            "carpeta": a.loca.carpeta.as_ref().map(|c| c.rsplit('/').next().unwrap_or(c)),
        },
    });
    let m = app.motor.lock().unwrap();
    let decks: Vec<Value> = m
        .decks
        .iter()
        .map(|k| {
            json!({ "ruta": k.cancion.as_ref().map(|c| &c.ruta), "seg": k.segundos(),
                    "vel": k.velocidad, "sonando": k.sonando })
        })
        .collect();
    let mut e = fijo;
    e["decks"] = json!(decks);
    e["activo"] = json!(m.activo);
    e["cruce"] = json!(m.cruce());
    e["mezclando"] = json!(m.en_transicion());
    e["pausado"] = json!(m.pausado);
    e["nivel"] = json!(m.nivel);
    e["fx"] = json!(m.efectos.ahora());
    e["sinBajos"] = json!(m.efectos.sin_bajos);
    e["cita"] = json!(m.cita.map(|c| json!({ "en": c.en, "pedida": c.pedida, "falta": m.falta_cita() })));
    e
}

/// Onda detallada, golpes y frases de lo que está cargado en un deck.
#[tauri::command(async)]
fn onda(app: State<App>, deck: usize) -> Option<Value> {
    let (c, p) = {
        let m = app.motor.lock().unwrap();
        let k = m.decks.get(deck)?;
        (k.cancion.clone()?, k.pista()?)
    };
    let hz = if c.duracion > 1500.0 { ONDA_HZ / 2 } else { ONDA_HZ };
    let [bajos, voces, brillos] = p.onda(hz).map(|v| base64(&v));
    let frases: Vec<_> = c.a.frases.iter().map(|f| (f.t, f.fuerza)).collect();
    Some(json!({ "ruta": c.ruta, "hz": hz, "bajos": bajos, "voces": voces, "brillos": brillos,
                 "golpes": c.a.golpes, "frases": frases, "mini": c.a.onda, "duracion": c.duracion }))
}

/// Carátula reducida, en JPEG. Vacía si la canción no trae.
#[tauri::command(async)]
fn caratula(app: State<App>, ruta: String) -> tauri::ipc::Response {
    tauri::ipc::Response::new(caratula_de(&app, &ruta))
}

fn caratula_de(app: &App, ruta: &str) -> Vec<u8> {
    // Solo canciones de la biblioteca: la pantalla no puede pedir cualquier archivo.
    let esta = app.dj.lock().unwrap().buscar(ruta).is_some();
    let v = esta.then(|| std::panic::catch_unwind(|| reducir(&rumbix::audio::caratula(Path::new(ruta))?)).ok().flatten());
    v.flatten().unwrap_or_default()
}

fn reducir(datos: &[u8]) -> Option<Vec<u8>> {
    let mut l = image::ImageReader::new(std::io::Cursor::new(datos)).with_guessed_format().ok()?;
    let mut limites = image::Limits::default();
    limites.max_alloc = Some(128 * 1024 * 1024);
    l.limits(limites);
    let img = l.decode().ok()?.thumbnail(220, 220).to_rgb8();
    let mut v = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, 84).encode_image(&img).ok()?;
    Some(v)
}

/// Todas las órdenes de la pantalla. Devuelve error si algo viene mal escrito.
#[tauri::command]
fn orden(app: State<App>, que: String, a: Value) -> Result<(), String> {
    ordenar(&app, &que, a)
}

fn ordenar(app: &App, que: &str, a: Value) -> Result<(), String> {
    let texto = |k: &str| a[k].as_str().map(str::to_string).ok_or(format!("falta {k}"));
    let numero = |k: &str| a[k].as_f64().filter(|n| n.is_finite()).ok_or(format!("falta {k}"));
    let si = |k: &str| a[k].as_bool().ok_or(format!("falta {k}"));
    let mut d = app.dj.lock().unwrap();
    match que {
        "alternar" => {
            let p = app.motor.lock().unwrap().pausado;
            d.alternar(&app.motor, p);
        }
        "mezclar" => {
            d.sin_esperar = d.mezclar_ya;
            d.mezclar_ya = true;
        }
        "votar" => d.votar(&texto("ruta")?, si("prendio")?),
        "elegir" => d.elegir(&texto("ruta")?, si("ya")?),
        "soltar" => d.soltar(),
        "fila" => {
            let v = a["rutas"].as_array().ok_or("faltan rutas")?;
            d.poner_fila(v.iter().filter_map(|r| r.as_str().map(str::to_string)).take(40).collect());
        }
        "fila_quitar" => d.quitar_de_fila(&texto("ruta")?),
        "saltar" => {
            let k = numero("deck")? as usize;
            app.motor.lock().unwrap().saltar(k.min(1), numero("seg")?);
        }
        "avisos" => d.avisos.clear(),
        "quitar" => d.quitar(&texto("ruta")?),
        "bpm" => d.corregir_bpm(&texto("ruta")?, if si("doble")? { 2.0 } else { 0.5 }),
        "olvidar_sonadas" => d.olvidar_sonadas(a["ruta"].as_str()),
        "genero" => d.poner_genero(&texto("ruta")?, &texto("genero")?),
        "efecto" => {
            let n = texto("nombre")?;
            let mut m = app.motor.lock().unwrap();
            if n == "bajos" {
                m.efectos.sin_bajos = !m.efectos.sin_bajos;
            } else {
                m.efecto(&n);
            }
        }
        "voz" => dj::tocar_voz(app.dj.clone(), app.motor.clone(), numero("cual")? as usize),
        "voz_quitar" => {
            let i = numero("cual")? as usize;
            if i < d.ajustes.voces.len() {
                d.ajustes.voces.remove(i);
                d.guardar_ajustes = true;
            }
        }
        "loca_ya" => {
            d.iniciar_loca(Local::now());
            app.motor.lock().unwrap().pausado = false;
        }
        "loca_fin" => d.terminar_loca(),
        "loca_poner" => {
            let r = texto("ruta")?;
            let l = &mut d.ajustes.loca.lista;
            match l.iter().position(|x| *x == r) {
                Some(i) => drop(l.remove(i)),
                None => l.push(r),
            }
            d.guardar_ajustes = true;
        }
        "loca_sin_carpeta" => d.quitar_carpeta_loca(),
        "loca_mover" => {
            let (r, hacia) = (texto("ruta")?, numero("hacia")? as isize);
            let l = &mut d.ajustes.loca.lista;
            if let Some(i) = l.iter().position(|x| *x == r) {
                let j = i.saturating_add_signed(hacia).min(l.len() - 1);
                l.swap(i, j);
            }
            d.guardar_ajustes = true;
        }
        "loca_ordenar" => {
            let v = d.ajustes.loca.lista.iter().filter_map(|r| d.buscar(r)).map(|c| c.as_ref()).collect();
            let orden = sugerir::ordenar(v);
            d.ajustes.loca.lista = orden;
            d.guardar_ajustes = true;
        }
        "loca_prendidas" => {
            let v = d.mas_prendidas(15);
            d.ajustes.loca.lista.extend(v);
            d.guardar_ajustes = true;
        }
        "ajuste" => {
            let clave = texto("clave")?;
            let s = &mut d.ajustes;
            match clave.as_str() {
                "automatico" => s.automatico = si("valor")?,
                "mezcla" => s.mezcla = numero("valor")?.clamp(3.0, 20.0) as f32,
                "volumen" => s.volumen = numero("valor")?.clamp(0.0, 1.0) as f32,
                "rumbo" => {
                    s.rumbo = match texto("valor")?.as_str() {
                        "Calmar" => Rumbo::Calmar,
                        "Subir" => Rumbo::Subir,
                        _ => Rumbo::Mantener,
                    }
                }
                "programada" => s.loca.programada = si("valor")?,
                "hora" => s.loca.hora = numero("valor")?.clamp(0.0, 23.0) as u32,
                "minuto" => s.loca.minuto = numero("valor")?.clamp(0.0, 59.0) as u32,
                "dura" => {
                    let n = numero("valor")?;
                    s.loca.dura_min = if n < 1.0 { 0 } else { n.clamp(5.0, 240.0) as u32 };
                }
                "anima" => s.loca.anima = si("valor")?,
                "corte" => s.loca.corte = numero("valor")?.clamp(0.0, 300.0) as u32,
                otra => return Err(format!("ajuste desconocido: {otra}")),
            }
            d.guardar_ajustes = true;
            if matches!(clave.as_str(), "programada" | "hora" | "minuto") {
                d.reprogramar();
            }
        }
        otra => return Err(format!("orden desconocida: {otra}")),
    }
    Ok(())
}

#[tauri::command]
async fn agregar(app: State<'_, App>, carpeta: bool) -> Result<(), String> {
    let v = rfd::AsyncFileDialog::new();
    let rutas: Vec<PathBuf> = if carpeta {
        v.pick_folder().await.into_iter().map(|f| f.path().to_path_buf()).collect()
    } else {
        let v = v.add_filter("Música", EXTENSIONES).pick_files().await;
        v.unwrap_or_default().iter().map(|f| f.path().to_path_buf()).collect()
    };
    if !rutas.is_empty() {
        dj::agregar(app.dj.clone(), rutas);
    }
    Ok(())
}

/// La persona escoge audios suyos (una voz, un saludo) para lanzarlos en la fiesta.
#[tauri::command]
async fn agregar_voz(app: State<'_, App>) -> Result<(), String> {
    let v = rfd::AsyncFileDialog::new().set_title("Tus voces y sonidos").add_filter("Audio", EXTENSIONES).pick_files().await;
    let mut d = app.dj.lock().unwrap();
    for f in v.unwrap_or_default() {
        let ruta = f.path().to_string_lossy().into_owned();
        let nombre = f.path().file_stem().map(|s| s.to_string_lossy().chars().take(24).collect()).unwrap_or_default();
        if d.ajustes.voces.len() < 8 && !d.ajustes.voces.iter().any(|v| v.ruta == ruta) {
            d.ajustes.voces.push(dj::Voz { nombre, ruta });
        }
    }
    d.guardar_ajustes = true;
    Ok(())
}

#[tauri::command]
fn telefono(app: State<App>, poner: Option<bool>) -> Result<Value, String> {
    if let Some(si) = poner {
        control::poner(&app, si)?;
    }
    Ok(control::datos(&app))
}

#[tauri::command]
async fn carpeta_loca(app: State<'_, App>) -> Result<(), String> {
    if let Some(f) = rfd::AsyncFileDialog::new().set_title("Carpeta de la hora loca").pick_folder().await {
        dj::carpeta_loca(app.dj.clone(), f.path().to_path_buf());
    }
    Ok(())
}

/// Dónde se publican las versiones (rama `rpm` del repositorio).
const VERSIONES: &str = "https://raw.githubusercontent.com/softwarelab7/Rumbix/rpm/version.txt";
const PROGRAMA: &str = "/usr/bin/rumbix";

fn numeros(v: &str) -> Vec<u32> {
    v.trim().split('.').filter_map(|n| n.parse().ok()).collect()
}

/// Lo que responde un programa, si terminó bien y parece un número de versión.
fn pedir_version(programa: &str, args: &[&str]) -> Option<String> {
    let r = std::process::Command::new(programa).args(args).output().ok()?;
    let v = String::from_utf8(r.stdout).ok()?.trim().to_string();
    (r.status.success() && v.len() < 20 && numeros(&v).len() == 3).then_some(v)
}

fn version_instalada() -> Option<String> {
    pedir_version("rpm", &["-q", "--qf", "%{VERSION}", "rumbix"])
}

/// ¿Hay una versión más nueva? `lista` dice que ya está instalada (la trajo el sistema)
/// y solo falta reabrir. Se pregunta únicamente si Rumbix viene del paquete de Fedora.
#[tauri::command]
async fn version_nueva(app: State<'_, App>) -> Result<Option<Value>, String> {
    if !app.instalado {
        return Ok(None);
    }
    let r = tauri::async_runtime::spawn_blocking(|| {
        let actual = numeros(env!("CARGO_PKG_VERSION"));
        if let Some(v) = version_instalada().filter(|v| numeros(v) > actual) {
            return Some(json!({ "version": v, "lista": true }));
        }
        let v = pedir_version("curl", &["-sfL", "--max-time", "10", VERSIONES])?;
        (numeros(&v) > actual).then(|| json!({ "version": v, "lista": false }))
    });
    r.await.map_err(|e| e.to_string())
}

/// Actualiza con el sistema de Fedora, que pide la contraseña en su propia ventana.
#[tauri::command]
async fn actualizar() -> Result<(), String> {
    let r = tauri::async_runtime::spawn_blocking(|| {
        let r = std::process::Command::new("pkexec")
            .args(["dnf", "-y", "--refresh", "upgrade", "rumbix"])
            .output()
            .map_err(|e| e.to_string())?;
        let hecha = version_instalada().is_some_and(|v| numeros(&v) > numeros(env!("CARGO_PKG_VERSION")));
        if hecha { Ok(()) } else { Err(String::from_utf8_lossy(&r.stderr).trim().to_string()) }
    });
    r.await.map_err(|e| e.to_string())?
}

/// Cierra esta ventana y abre la versión recién instalada.
#[tauri::command]
fn reabrir(app: State<App>, ventana: tauri::AppHandle) -> Result<(), String> {
    app.motor.lock().unwrap().pausado = true;
    dj::guardar(&app.dj);
    std::process::Command::new("sh")
        .args(["-c", "sleep 0.7; exec \"$0\"", PROGRAMA])
        .spawn()
        .map_err(|e| e.to_string())?;
    ventana.exit(0);
    Ok(())
}

fn main() {
    let instalado = std::env::current_exe().is_ok_and(|p| p == std::path::Path::new(PROGRAMA));
    let dj = Arc::new(Mutex::new(Dj::abrir()));
    let (motor, _stream) = if std::env::var_os("RUMBIX_SIN_AUDIO").is_some() {
        (motor::salida_simulada(), None)
    } else {
        match motor::abrir_salida() {
            Ok((m, s)) => (m, Some(s)),
            Err(e) => {
                dj.lock().unwrap().avisos.push(format!("Sin sonido: {e} Conéctalos y vuelve a abrir."));
                (Arc::new(Mutex::new(Motor::nuevo(44100))), None)
            }
        }
    };
    dj::correr(dj.clone(), motor.clone());
    let mut rutas = dj.lock().unwrap().por_actualizar();
    rutas.extend(std::env::args().skip(1).map(PathBuf::from));
    if !rutas.is_empty() {
        dj::agregar(dj.clone(), rutas);
    }

    dj::vigilar(dj.clone());
    dj::completar_generos(dj.clone());

    let app = App { dj: dj.clone(), motor, instalado };
    if dj.lock().unwrap().ajustes.control
        && let Err(e) = control::arrancar(&app)
    {
        dj.lock().unwrap().avisos.push(e);
    }

    let soltar = dj.clone();
    let al_salir = dj.clone();
    tauri::Builder::default()
        .manage(app)
        .invoke_handler(tauri::generate_handler![biblioteca, estado, onda, orden, agregar, carpeta_loca, caratula, agregar_voz, telefono, version_nueva, actualizar, reabrir])
        .on_window_event(move |_, e| {
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = e {
                dj::agregar(soltar.clone(), paths.clone());
            }
        })
        .build(tauri::generate_context!())
        .expect("no se pudo abrir la ventana")
        .run(move |_, e| {
            if let tauri::RunEvent::Exit = e {
                dj::guardar(&al_salir);
            }
        });
}
