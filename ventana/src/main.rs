#![recursion_limit = "256"]
//! Ventana de Rumbix en Tauri. La pantalla (carpeta `ui`) solo pinta y manda órdenes:
//! todo lo que decide y suena sigue en el motor de Rust.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Local;
mod control;
mod vela;

use rumbix::analisis::Cancion;
use rumbix::audio::EXTENSIONES;
use rumbix::dj::{self, Dj};
use rumbix::audio::Pista;
use rumbix::fiesta::Suerte;
use rumbix::genero;
use rumbix::grabar::{Grabacion, Trozo};
use rumbix::motor::{self, Motor};
use rumbix::salida::{self, Salida};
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
    /// `None` cuando se prueba sin sonido.
    salida: Option<Arc<Salida>>,
    grabacion: Arc<Mutex<Option<Grabacion>>>,
    /// Se abrió desde el paquete de Fedora. Se mira al arrancar: después de actualizar ya no se sabe.
    instalado: bool,
}

fn ficha(c: &Cancion, d: &Dj) -> Value {
    let v = d.votos(&c.ruta);
    json!({
        "ruta": c.ruta, "titulo": c.titulo, "artista": c.artista, "duracion": c.duracion,
        "bpm": c.a.bpm, "camelot": c.a.tonalidad.camelot(), "tono": c.a.tonalidad.nombre(),
        "num": c.a.tonalidad.numero(), "menor": c.a.tonalidad.menor,
        "falla": c.falla, "genero": genero::de(c, &d.ajustes.generos), "energia": c.a.energia, "prende": v.prende, "enfria": v.enfria,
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
        "enCola": d.cola(),
        "antes": d.sonaron_antes(3),
        "pedidos": d.extra.pedidos.iter().filter(|p| p.suerte == Suerte::Espera).map(|p| json!({
            "id": p.id, "ruta": p.ruta, "quien": p.quien, "votos": p.votos.len(),
        })).collect::<Vec<_>>(),
        "perfiles": a.perfiles.iter().map(|p| &p.nombre).collect::<Vec<_>>(),
        "perfil": a.perfil,
        "cierre": a.cierre.map(|c| c - ahora.timestamp()),
        "ultima": a.ultima,
        "ultimaPuesta": d.extra.ultima_puesta,
        "cerrada": d.extra.cerrada,
        "retomar": d.extra.retomar.as_ref().filter(|_| d.sonando.is_none()).map(|r| json!({
            "ruta": r.sonando, "seg": r.seg, "hace": ahora.timestamp() - r.cuando, "loca": r.loca.is_some(),
        })),
        "musica": a.musica,
        "malas": d.extra.malas.iter().map(|(r, e)| json!([r.rsplit('/').next(), e])).collect::<Vec<_>>(),
        "audifonos": a.audifonos,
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
    e["cita"] = json!(m.cita.map(|c| json!({ "en": c.en, "cue": c.cue, "pedida": c.pedida, "falta": m.falta_cita() })));
    drop(m);
    e["sinParlantes"] = json!(app.salida.as_ref().is_some_and(|s| !s.bien.load(std::sync::atomic::Ordering::Relaxed)));
    e["previa"] = json!(app.salida.as_ref().and_then(|s| {
        let p = s.previa.lock().unwrap();
        p.ruta.as_ref().map(|r| json!([r, p.segundos()]))
    }));
    e["graba"] = json!(app.grabacion.lock().unwrap().as_ref().map(|g| g.estado.lock().unwrap().segundos));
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
    Some(onda_json(&c, &p))
}

/// La onda de una canción que todavía no está cargada: la que sigue, para verla venir.
#[tauri::command(async)]
fn onda_de(app: State<App>, ruta: String) -> Option<Value> {
    let c = app.dj.lock().unwrap().buscar(&ruta).cloned()?;
    let p = std::panic::catch_unwind(|| rumbix::audio::Pista::cargar(Path::new(&ruta))).ok()?.ok()?;
    Some(onda_json(&c, &p))
}

fn onda_json(c: &rumbix::analisis::Cancion, p: &rumbix::audio::Pista) -> Value {
    let hz = if c.duracion > 1500.0 { ONDA_HZ / 2 } else { ONDA_HZ };
    let [bajos, voces, brillos] = p.onda(hz).map(|v| base64(&v));
    let frases: Vec<_> = c.a.frases.iter().map(|f| (f.t, f.fuerza)).collect();
    json!({ "ruta": c.ruta, "hz": hz, "bajos": bajos, "voces": voces, "brillos": brillos,
                 "golpes": c.a.golpes, "frases": frases, "mini": c.a.onda, "duracion": c.duracion })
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

/// La próxima vez que el reloj marque esa hora, hoy o mañana.
fn proxima(hora: u32, minuto: u32) -> Result<i64, String> {
    let ahora = Local::now();
    let hoy = ahora.date_naive();
    [hoy, hoy + chrono::Days::new(1)]
        .iter()
        .filter_map(|d| d.and_hms_opt(hora, minuto, 0)?.and_local_timezone(Local).earliest())
        .find(|t| *t > ahora)
        .map(|t| t.timestamp())
        .ok_or("esa hora no existe hoy".into())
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
        "retomar" => {
            app.motor.lock().unwrap().pausado = false;
            d.retomar_noche(Local::now());
        }
        "retomar_no" => d.no_retomar(),
        "cierre" => {
            let hora = if a["hora"].is_null() {
                None
            } else {
                Some(proxima(numero("hora")?.clamp(0.0, 23.0) as u32, numero("minuto")?.clamp(0.0, 59.0) as u32)?)
            };
            d.poner_cierre(hora);
        }
        "cierre_mas" => {
            let c = d.ajustes.cierre.ok_or("no hay hora de cierre")?;
            d.poner_cierre(Some(c + (numero("minutos")?.clamp(5.0, 120.0) as i64) * 60));
        }
        "ultima" => {
            let r = a["ruta"].as_str().map(str::to_string);
            if r.as_ref().is_some_and(|r| d.buscar(r).is_none()) {
                return Err("esa canción no está en tu música".into());
            }
            d.ajustes.ultima = r;
            let c = d.ajustes.cierre;
            d.poner_cierre(c);
        }
        "pedido_anotar" => {
            d.pedir(&texto("ruta")?, a["quien"].as_str().unwrap_or_default(), "dj")?;
        }
        "pedido_si" => match a["donde"].as_str() {
            Some("sigue") => d.aceptar_en(numero("id")? as u32, true),
            Some("cola") => d.aceptar_en(numero("id")? as u32, false),
            _ => d.aceptar_pedido(numero("id")? as u32),
        },
        "a_la_cola" => {
            let r = texto("ruta")?;
            if d.buscar(&r).is_none() {
                return Err("esa canción no está en tu música".into());
            }
            d.a_la_cola(r);
        }
        "pedido_no" => d.rechazar_pedido(numero("id")? as u32),
        "perfil_guardar" => d.guardar_perfil(&texto("nombre")?),
        "perfil_usar" => d.usar_perfil(&texto("nombre")?),
        "perfil_borrar" => d.borrar_perfil(&texto("nombre")?),
        "musica_quitar" => {
            let r = texto("ruta")?;
            d.ajustes.musica.retain(|m| *m != r);
            d.guardar_ajustes = true;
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
        "ajuste" if a["clave"] == "rumbo" => d.cambiar_rumbo(match texto("valor")?.as_str() {
            "Comida" => Rumbo::Comida,
            "Calmar" => Rumbo::Calmar,
            "Subir" => Rumbo::Subir,
            _ => Rumbo::Mantener,
        }),
        "ajuste" => {
            let clave = texto("clave")?;
            let s = &mut d.ajustes;
            match clave.as_str() {
                "automatico" => s.automatico = si("valor")?,
                "mezcla" => s.mezcla = numero("valor")?.clamp(3.0, 20.0) as f32,
                "volumen" => s.volumen = numero("valor")?.clamp(0.0, 1.0) as f32,
                "programada" => s.loca.programada = si("valor")?,
                "hora" => s.loca.hora = numero("valor")?.clamp(0.0, 23.0) as u32,
                "minuto" => s.loca.minuto = numero("valor")?.clamp(0.0, 59.0) as u32,
                "dura" => {
                    let n = numero("valor")?;
                    s.loca.dura_min = if n < 1.0 { 0 } else { n.clamp(5.0, 240.0) as u32 };
                }
                "audifonos" => s.audifonos = a["valor"].as_str().map(str::to_string),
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

/// Escoge una carpeta: hoy la música sale solo de las que se escojan aquí.
#[tauri::command]
async fn musica_de(app: State<'_, App>) -> Result<(), String> {
    if let Some(f) = rfd::AsyncFileDialog::new().set_title("¿De qué carpeta sale la música hoy?").pick_folder().await {
        let p = f.path().canonicalize().unwrap_or(f.path().to_path_buf());
        let r = p.to_string_lossy().into_owned();
        {
            let mut d = app.dj.lock().unwrap();
            if !d.ajustes.musica.contains(&r) {
                d.ajustes.musica.push(r);
            }
            d.guardar_ajustes = true;
        }
        dj::agregar(app.dj.clone(), vec![p]);
    }
    Ok(())
}

/// Empieza o termina de grabar la noche. Devuelve dónde quedó el archivo al terminar.
#[tauri::command(async)]
fn grabar(app: State<App>) -> Result<Option<String>, String> {
    cambiar_grabacion(&app)
}

fn cambiar_grabacion(app: &App) -> Result<Option<String>, String> {
    let suena = app.dj.lock().unwrap().sonando.as_ref().map(|c| nombre_de(c));
    // Se quita primero del motor, para que nada siga escribiendo.
    let mut g = app.grabacion.lock().unwrap();
    if let Some(vieja) = g.take() {
        app.motor.lock().unwrap().grabadora = None;
        let estado = vieja.estado.clone();
        drop(vieja);
        // Se espera a que el archivo quede cerrado.
        for _ in 0..100 {
            if estado.lock().unwrap().lista {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let e = estado.lock().unwrap();
        return match &e.error {
            Some(x) => Err(x.clone()),
            None => Ok(Some(e.archivo.to_string_lossy().into_owned())),
        };
    }
    let nueva = Grabacion::empezar()?;
    if let Some(c) = suena {
        let _ = nueva.tubo.try_send(Trozo::Entra(c));
    }
    app.motor.lock().unwrap().grabadora = Some(nueva.tubo.clone());
    *g = Some(nueva);
    Ok(None)
}

/// Al salir de la app, el archivo queda completo.
fn cerrar_grabacion(app: &App) {
    app.motor.lock().unwrap().grabadora = None;
    let Some(g) = app.grabacion.lock().unwrap().take() else { return };
    let e = g.estado.clone();
    drop(g);
    for _ in 0..60 {
        if e.lock().unwrap().lista {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn nombre_de(c: &Cancion) -> String {
    if c.artista.is_empty() { c.titulo.clone() } else { format!("{} — {}", c.titulo, c.artista) }
}

/// Las tarjetas donde se pueden conectar unos audífonos aparte de los parlantes.
#[tauri::command(async)]
fn salidas() -> Vec<(String, String)> {
    salida::salidas()
}

/// Escucha una canción solo en los audífonos. Sin ruta, se calla.
#[tauri::command(async)]
fn previa(app: State<App>, ruta: Option<String>, salto: Option<f64>) -> Result<(), String> {
    let Some(s) = &app.salida else { return Ok(()) };
    if let Some(x) = salto {
        s.previa.lock().unwrap().saltar(x);
        return Ok(());
    }
    let Some(ruta) = ruta else {
        s.previa.lock().unwrap().quitar();
        return Ok(());
    };
    let (c, id) = {
        let d = app.dj.lock().unwrap();
        (d.buscar(&ruta).cloned().ok_or("esa canción ya no está")?, d.ajustes.audifonos.clone())
    };
    *s.audifonos.lock().unwrap() = Some(id.ok_or("primero escoge dónde están los audífonos")?);
    let p = std::panic::catch_unwind(|| Pista::cargar(Path::new(&ruta))).unwrap_or(Err("está dañada".into()))?;
    s.previa.lock().unwrap().poner(ruta, Arc::new(p), c.a.ganancia, c.a.inicio as f64);
    Ok(())
}

#[tauri::command]
fn invitados(app: State<App>, poner: Option<bool>) -> Result<Value, String> {
    if let Some(si) = poner {
        control::poner_pedidos(&app, si)?;
    }
    Ok(control::datos_pedidos(&app))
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
    cerrar_grabacion(&app);
    dj::guardar(&app.dj);
    std::process::Command::new("sh")
        .args(["-c", "sleep 0.7; exec \"$0\"", PROGRAMA])
        .spawn()
        .map_err(|e| e.to_string())?;
    ventana.exit(0);
    Ok(())
}

/// Lo que se hace al lado de la música: que el computador no se duerma y anotar lo que se graba.
fn acompanar(app: App) {
    std::thread::spawn(move || {
        let mut vela = vela::Vela::default();
        let mut anotada: Option<String> = None;
        let mut callada = 0u32;
        let mut acabada = false;
        loop {
            let (c, cerrada) = {
                let d = app.dj.lock().unwrap();
                (d.sonando.clone(), d.extra.cerrada)
            };
            // Se acabó la fiesta: la grabación termina ahí, sin horas de silencio al final.
            if cerrada && !acabada && app.grabacion.lock().unwrap().is_some() {
                let aviso = match cambiar_grabacion(&app) {
                    Ok(Some(f)) => format!("La noche quedó grabada en {f}"),
                    Ok(None) => String::new(),
                    Err(e) => e,
                };
                if !aviso.is_empty() {
                    app.dj.lock().unwrap().avisos.push(aviso);
                }
            }
            acabada = cerrada;
            let suena = { let m = app.motor.lock().unwrap(); m.suena() && !m.pausado };
            // Una pausa corta no cuenta: se deja dormir a los cinco minutos de silencio.
            callada = if suena { 0 } else { callada.saturating_add(1) };
            vela.poner(c.is_some() && callada < 600);

            let ruta = c.as_ref().map(|c| c.ruta.clone());
            // Nunca se pide el candado del DJ con este en la mano: se trabarían entre los dos.
            let mut falla = None;
            let mut g = app.grabacion.lock().unwrap();
            if let Some(x) = g.as_ref() {
                if ruta != anotada
                    && let (Some(c), Some(_)) = (&c, &anotada)
                {
                    let _ = x.tubo.try_send(Trozo::Entra(nombre_de(c)));
                }
                // El disco se llenó o algo falló: se avisa y se deja de grabar. La fiesta sigue.
                let error = x.estado.lock().unwrap().error.clone();
                if let Some(e) = error {
                    *g = None;
                    falla = Some(e);
                }
            }
            drop(g);
            if let Some(e) = falla {
                app.motor.lock().unwrap().grabadora = None;
                app.dj.lock().unwrap().avisos.push(e);
            }
            anotada = ruta;
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

fn main() {
    let instalado = std::env::current_exe().is_ok_and(|p| p == std::path::Path::new(PROGRAMA));
    let dj = Arc::new(Mutex::new(Dj::abrir()));
    let simulada = std::env::var_os("RUMBIX_SIN_AUDIO").is_some();
    let motor = if simulada { motor::salida_simulada() } else { Arc::new(Mutex::new(Motor::nuevo(44100))) };
    let salida = (!simulada).then(|| Arc::new(salida::abrir(motor.clone())));
    dj::correr(dj.clone(), motor.clone());
    let mut rutas = dj.lock().unwrap().por_actualizar();
    rutas.extend(std::env::args().skip(1).map(PathBuf::from));
    if !rutas.is_empty() {
        dj::agregar(dj.clone(), rutas);
    }

    dj::vigilar(dj.clone());
    dj::completar_generos(dj.clone());

    let app = App { dj: dj.clone(), motor, salida, grabacion: Default::default(), instalado };
    acompanar(app.clone());
    if { let a = &dj.lock().unwrap().ajustes; a.control || a.pedidos }
        && let Err(e) = control::arrancar(&app)
    {
        dj.lock().unwrap().avisos.push(e);
    }

    let soltar = dj.clone();
    let al_salir = dj.clone();
    let al_salir_app = app.clone();
    tauri::Builder::default()
        .manage(app)
        .invoke_handler(tauri::generate_handler![biblioteca, estado, onda, onda_de, orden, agregar, carpeta_loca, caratula, agregar_voz, telefono, invitados, musica_de, grabar, salidas, previa, version_nueva, actualizar, reabrir])
        .on_window_event(move |_, e| {
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = e {
                dj::agregar(soltar.clone(), paths.clone());
            }
        })
        .build(tauri::generate_context!())
        .expect("no se pudo abrir la ventana")
        .run(move |_, e| {
            if let tauri::RunEvent::Exit = e {
                cerrar_grabacion(&al_salir_app);
                dj::guardar(&al_salir);
            }
        });
}
