//! El "cerebro": guarda la biblioteca, decide qué sigue, lanza las mezclas y la hora loca.
//!
//! Corre en su propio hilo para que la fiesta siga aunque la ventana esté minimizada.
//! Orden de candados: primero Dj, después Motor. Nunca al revés.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Local, NaiveTime, TimeDelta};
use serde::{Deserialize, Serialize};

use crate::analisis::{self, Cancion};
use crate::audio::{EXTENSIONES, Pista};
use crate::motor::{CORTE_RAPIDO, Motor};
use crate::sugerir::{self, Pista as Votos, Rumbo, Sugerencia};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub automatico: bool,
    pub rumbo: Rumbo,
    /// Segundos que dura cada mezcla.
    pub mezcla: f32,
    pub volumen: f32,
    pub loca: HoraLoca,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HoraLoca {
    pub programada: bool,
    pub hora: u32,
    pub minuto: u32,
    pub dura_min: u32,
    /// Segundos por canción; 0 = canción completa.
    pub corte: u32,
    pub lista: Vec<String>,
    /// Carpeta elegida para la hora loca y las canciones que llegaron por ella.
    pub carpeta: Option<String>,
    pub de_carpeta: Vec<String>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            automatico: true,
            rumbo: Rumbo::Mantener,
            mezcla: 10.0,
            volumen: 0.9,
            loca: HoraLoca::default(),
        }
    }
}

impl Default for HoraLoca {
    fn default() -> Self {
        Self { programada: false, hora: 0, minuto: 0, dura_min: 60, corte: 90, lista: vec![], carpeta: None, de_carpeta: vec![] }
    }
}

pub struct LocaActiva {
    pub fin: DateTime<Local>,
    pub faltan: VecDeque<String>,
}

#[derive(Default)]
pub struct Progreso {
    pub hechas: usize,
    pub total: usize,
}

pub struct Dj {
    pub biblioteca: Vec<Arc<Cancion>>,
    pub ajustes: Ajustes,
    pub progreso: Progreso,
    pub sugerencias: Vec<Sugerencia>,
    pub sonando: Option<Arc<Cancion>>,
    /// Lo que sigue y si lo eligió la persona.
    pub siguiente: Option<(String, bool)>,
    pub cargada: Option<String>,
    pub ya_sonaron: HashSet<String>,
    pub mezclar_ya: bool,
    pub loca: Option<LocaActiva>,
    pub proxima_loca: Option<DateTime<Local>>,
    pub avisos: Vec<String>,
    /// Cómo respondió la gente a cada canción, de todas las fiestas.
    pub pista: HashMap<String, Votos>,
    /// Último voto: (canción, prendió). Permite corregirlo mientras suena.
    pub voto: Option<(String, bool)>,
    guardar_pista: bool,
    /// Segundo toque en "Mezclar ya": entra en el próximo golpe sin esperar la frase.
    pub sin_esperar: bool,
    /// La próxima mezcla es la que abre la hora loca.
    abre_loca: bool,
    rotas: HashSet<String>,
    guardar_biblioteca: bool,
    pub guardar_ajustes: bool,
    /// Cambia cuando hay algo nuevo que mostrar en la biblioteca.
    pub revision: u64,
}

fn carpeta_datos() -> PathBuf {
    std::env::var_os("RUMBIX_DATOS")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|d| d.join("rumbix")))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn leer<T: for<'a> Deserialize<'a>>(archivo: &str) -> Option<T> {
    let texto = std::fs::read_to_string(carpeta_datos().join(archivo)).ok()?;
    serde_json::from_str(&texto).ok()
}

/// Escribe en un archivo temporal y renombra, para no dañar lo guardado si se corta la luz.
fn escribir(archivo: &str, texto: &str) -> std::io::Result<()> {
    let dir = carpeta_datos();
    std::fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{archivo}.tmp"));
    std::fs::write(&tmp, texto)?;
    std::fs::rename(tmp, dir.join(archivo))
}

pub fn proxima(ahora: DateTime<Local>, hora: u32, minuto: u32) -> Option<DateTime<Local>> {
    let t = NaiveTime::from_hms_opt(hora, minuto, 0)?;
    (0..=2)
        .filter_map(|d| (ahora.date_naive() + TimeDelta::days(d)).and_time(t).and_local_timezone(Local).earliest())
        .find(|x| *x > ahora)
}

impl Dj {
    pub fn abrir() -> Self {
        // La app se llamaba Mezclador: si hay datos con ese nombre, se conservan.
        if let Some(base) = dirs::data_dir()
            && !base.join("rumbix").exists()
        {
            let _ = std::fs::rename(base.join("mezclador"), base.join("rumbix"));
        }
        let ajustes: Ajustes = leer("ajustes.json").unwrap_or_default();
        let biblioteca: Vec<Cancion> = leer("biblioteca.json").unwrap_or_default();
        let mut dj = Self {
            biblioteca: biblioteca.into_iter().map(Arc::new).collect(),
            ajustes,
            progreso: Progreso::default(),
            sugerencias: vec![],
            sonando: None,
            siguiente: None,
            cargada: None,
            ya_sonaron: HashSet::new(),
            mezclar_ya: false,
            loca: None,
            proxima_loca: None,
            avisos: vec![],
            pista: leer("pista.json").unwrap_or_default(),
            voto: None,
            sin_esperar: false,
            abre_loca: false,
            guardar_pista: false,
            rotas: HashSet::new(),
            guardar_biblioteca: false,
            guardar_ajustes: false,
            revision: 0,
        };
        dj.reprogramar();
        dj
    }

    pub fn buscar(&self, ruta: &str) -> Option<&Arc<Cancion>> {
        self.biblioteca.iter().find(|c| c.ruta == ruta)
    }

    /// Se llama cada vez que cambian la hora o el interruptor de la hora loca.
    pub fn reprogramar(&mut self) {
        let l = &self.ajustes.loca;
        self.proxima_loca =
            if l.programada { proxima(Local::now(), l.hora, l.minuto) } else { None };
        self.guardar_ajustes = true;
    }

    pub fn elegir(&mut self, ruta: &str, ya: bool) {
        self.rotas.remove(ruta);
        self.siguiente = Some((ruta.to_string(), true));
        self.mezclar_ya |= ya;
    }

    /// El botón de empezar, pausar y seguir.
    pub fn alternar(&mut self, motor: &Mutex<Motor>, pausado: bool) {
        if self.sonando.is_some() {
            motor.lock().unwrap().pausado = !pausado;
            return;
        }
        // Primer "play": arranca con lo elegido o con algo suave de la biblioteca.
        if self.siguiente.is_none()
            && let Some(c) = self.biblioteca.iter().min_by(|a, b| {
                let p = |c: &Cancion| (self.ajustes.loca.lista.contains(&c.ruta), c.a.energia);
                let (x, y) = (p(a), p(b));
                x.0.cmp(&y.0).then(x.1.total_cmp(&y.1))
            })
        {
            let r = c.ruta.clone();
            self.elegir(&r, true);
        }
        self.mezclar_ya = true;
        motor.lock().unwrap().pausado = false;
    }

    /// Suelta la canción elegida a mano para que la app vuelva a escoger.
    pub fn soltar(&mut self) {
        self.siguiente = None;
        self.mezclar_ya = false;
        self.sin_esperar = false;
        self.recalcular();
        self.decidir();
    }

    pub fn iniciar_loca(&mut self, ahora: DateTime<Local>) {
        let l = &self.ajustes.loca;
        self.loca = Some(LocaActiva {
            fin: ahora + TimeDelta::minutes(l.dura_min as i64),
            faltan: l.lista.iter().filter(|r| !self.rotas.contains(*r)).cloned().collect(),
        });
        self.siguiente = None;
        self.mezclar_ya = true;
        self.abre_loca = true;
        // Fue una sola vez: no se repite mañana sin que la persona la vuelva a programar.
        self.ajustes.loca.programada = false;
        self.proxima_loca = None;
        self.guardar_ajustes = true;
        self.recalcular();
    }

    pub fn terminar_loca(&mut self) {
        self.loca = None;
        self.abre_loca = false;
        if matches!(self.siguiente, Some((_, false))) {
            self.siguiente = None;
        }
        self.recalcular();
    }

    fn poner_de_carpeta(&mut self, ruta: &str) {
        let l = &mut self.ajustes.loca;
        if !l.lista.iter().any(|r| r == ruta) {
            l.lista.push(ruta.to_string());
            l.de_carpeta.push(ruta.to_string());
            self.guardar_ajustes = true;
        }
    }

    /// Deja de usar la carpeta: salen las canciones que llegaron por ella, no las elegidas a mano.
    pub fn quitar_carpeta_loca(&mut self) {
        let l = &mut self.ajustes.loca;
        l.carpeta = None;
        let de: HashSet<String> = l.de_carpeta.drain(..).collect();
        l.lista.retain(|r| !de.contains(r));
        self.guardar_ajustes = true;
    }

    pub fn quitar(&mut self, ruta: &str) {
        self.biblioteca.retain(|c| c.ruta != ruta);
        self.ajustes.loca.lista.retain(|r| r != ruta);
        if self.siguiente.as_ref().is_some_and(|s| s.0 == ruta) {
            self.siguiente = None;
        }
        self.guardar_biblioteca = true;
        self.revision += 1;
        self.guardar_ajustes = true;
    }

    /// Corrige a mano un BPM que salió al doble o a la mitad.
    pub fn corregir_bpm(&mut self, ruta: &str, por: f32) {
        if let Some(c) = self.biblioteca.iter_mut().find(|c| c.ruta == ruta) {
            Arc::make_mut(c).a.bpm *= por;
            self.guardar_biblioteca = true;
        self.revision += 1;
        }
    }

    pub fn votos(&self, ruta: &str) -> Votos {
        self.pista.get(ruta).copied().unwrap_or_default()
    }

    /// La pista se prendió (o se enfrió) con esta canción. Un voto por cada vez que suena:
    /// repetir el mismo lo quita y tocar el otro lo cambia.
    pub fn votar(&mut self, ruta: &str, prendio: bool) {
        let v = self.pista.entry(ruta.to_string()).or_default();
        let previo = self.voto.take().filter(|(r, _)| r == ruta).map(|(_, p)| p);
        match previo {
            Some(true) => v.prende = v.prende.saturating_sub(1),
            Some(false) => v.enfria = v.enfria.saturating_sub(1),
            None => {}
        }
        if previo != Some(prendio) {
            if prendio {
                v.prende += 1;
            } else {
                v.enfria += 1;
            }
            self.voto = Some((ruta.to_string(), prendio));
        }
        self.guardar_pista = true;
        self.revision += 1;
    }

    /// Las que más han prendido la pista, para llenar la lista de la hora loca.
    pub fn mas_prendidas(&self, cuantas: usize) -> Vec<String> {
        let mut v: Vec<(&String, f32)> = self
            .biblioteca
            .iter()
            .map(|c| (&c.ruta, self.votos(&c.ruta).valor()))
            .filter(|(r, v)| *v > 0.0 && !self.ajustes.loca.lista.contains(r))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.into_iter().take(cuantas).map(|(r, _)| r.clone()).collect()
    }

    /// Canciones analizadas con una versión anterior de la app.
    pub fn por_actualizar(&self) -> Vec<PathBuf> {
        self.biblioteca
            .iter()
            .filter(|c| c.version != analisis::VERSION)
            .map(|c| PathBuf::from(&c.ruta))
            .filter(|p| p.exists())
            .collect()
    }

    pub fn rumbo(&self) -> Rumbo {
        if self.loca.is_some() { Rumbo::Tope } else { self.ajustes.rumbo }
    }

    pub fn recalcular(&mut self) {
        let Some(actual) = self.sonando.clone() else {
            self.sugerencias.clear();
            return;
        };
        let rumbo = self.rumbo();
        // Las de la hora loca se guardan para ese momento, no se gastan antes.
        let reservadas: HashSet<&String> =
            if self.loca.is_none() { self.ajustes.loca.lista.iter().collect() } else { HashSet::new() };
        let calcular = |repetir: bool| {
            sugerir::sugerir(
                &actual,
                self.biblioteca.iter().map(|c| c.as_ref()),
                rumbo,
                |r| {
                    !self.rotas.contains(r)
                        && (repetir
                            || (!self.ya_sonaron.contains(r) && !reservadas.iter().any(|x| *x == r)))
                },
                |r| self.votos(r),
                3,
            )
        };
        let mut s = calcular(false);
        if s.is_empty() {
            // Ya sonó todo: se permite repetir antes que dejar la fiesta en silencio.
            s = calcular(true);
        }
        self.sugerencias = s;
    }

    /// Decide qué canción sigue: lo que eligió la persona, la lista loca, o la mejor sugerencia.
    fn decidir(&mut self) {
        if let Some((_, true)) = self.siguiente {
            return;
        }
        if let Some(l) = &mut self.loca {
            while l.faltan.front().is_some_and(|r| self.rotas.contains(r)) {
                l.faltan.pop_front();
            }
            if let Some(r) = l.faltan.front() {
                self.siguiente = Some((r.clone(), false));
                return;
            }
        }
        let quiere = self.ajustes.automatico || self.loca.is_some() || self.mezclar_ya;
        if !quiere {
            self.siguiente = None;
            return;
        }
        // Si ya está cargada en el deck no se cambia de opinión a última hora.
        if let (Some((r, _)), Some(c)) = (&self.siguiente, &self.cargada)
            && r == c
            && !self.mezclar_ya
            && self.sugerencias.iter().any(|s| s.ruta == *r)
        {
            return;
        }
        let mejor = self.sugerencias.first().map(|s| s.ruta.clone()).or_else(|| {
            // Nada sonando todavía y la hora loca arrancó sin lista: la más movida.
            let l = self.loca.is_some() && self.sonando.is_none();
            l.then(|| {
                self.biblioteca
                    .iter()
                    .filter(|c| !self.rotas.contains(&c.ruta))
                    .max_by(|a, b| {
                        let p = |c: &Cancion| c.a.energia + 6.0 * self.votos(&c.ruta).valor();
                        p(a).total_cmp(&p(b))
                    })
                    .map(|c| c.ruta.clone())
            })
            .flatten()
        });
        self.siguiente = mejor.map(|r| (r, false));
    }
}

pub fn guardar(dj: &Mutex<Dj>) {
    let (b, a, p) = {
        let mut d = dj.lock().unwrap();
        let b = d.guardar_biblioteca.then(|| d.biblioteca.clone());
        let a = d.guardar_ajustes.then(|| d.ajustes.clone());
        let p = d.guardar_pista.then(|| d.pista.clone());
        d.guardar_pista = false;
        d.guardar_biblioteca = false;
        d.guardar_ajustes = false;
        (b, a, p)
    };
    let mut errores = vec![];
    if let Some(b) = b {
        let v: Vec<&Cancion> = b.iter().map(|c| c.as_ref()).collect();
        errores.extend(escribir("biblioteca.json", &serde_json::to_string(&v).unwrap()).err());
    }
    if let Some(a) = a {
        errores.extend(escribir("ajustes.json", &serde_json::to_string_pretty(&a).unwrap()).err());
    }
    if let Some(p) = p {
        errores.extend(escribir("pista.json", &serde_json::to_string(&p).unwrap()).err());
    }
    for e in errores {
        dj.lock().unwrap().avisos.push(format!("No pude guardar los datos: {e}"));
    }
}

/// Un paso del DJ. Se llama varias veces por segundo.
pub fn paso(dj: &Mutex<Dj>, motor: &Mutex<Motor>, ahora: DateTime<Local>) {
    let por_cargar = {
        let mut d = dj.lock().unwrap();
        // La mezcla programada arranca dentro del motor, en el instante exacto; aquí se anota.
        let entrada = {
            let mut m = motor.lock().unwrap();
            let c = m.decks[m.activo].cancion.clone();
            std::mem::take(&mut m.entro).then_some(c).flatten()
        };
        if let Some(c) = entrada {
            anotar(&mut d, c);
        }
        if d.proxima_loca.is_some_and(|t| ahora >= t) {
            d.iniciar_loca(ahora);
            motor.lock().unwrap().pausado = false;
        }
        if d.loca.as_ref().is_some_and(|l| ahora >= l.fin) {
            d.terminar_loca();
        }
        d.recalcular();
        d.decidir();

        let (suena, mezclando, mut limite, seg, entrada, vel, cita) = {
            let mut m = motor.lock().unwrap();
            m.volumen = d.ajustes.volumen;
            if !m.en_transicion() {
                m.corta = d.abre_loca;
            }
            let k = &m.decks[m.activo];
            let fin = k.cancion.as_ref().map_or(0.0, |c| c.a.fin as f64);
            (m.suena(), m.en_transicion(), fin, k.segundos(), k.entrada, k.velocidad.max(0.5), m.cita)
        };
        if mezclando {
            return;
        }
        // En la hora loca se puede cortar cada canción a los N segundos.
        let mezcla = d.ajustes.mezcla as f64;
        if d.loca.is_some() && d.ajustes.loca.corte > 0 {
            limite = limite.min(entrada + d.ajustes.loca.corte as f64 + mezcla);
        }
        let resta = if suena { (limite - seg) / vel } else { 0.0 };
        let Some((ruta, _)) = d.siguiente.clone() else {
            d.mezclar_ya = false;
            motor.lock().unwrap().cita = None;
            return;
        };
        // Sin nada sonando solo se arranca si la persona dio la orden o si la anterior se acabó.
        let empezar = d.mezclar_ya || (!suena && d.sonando.is_some());
        // Se carga con tiempo para poder escoger entre varias frases del final.
        if !empezar && resta > mezcla * 2.0 + 30.0 {
            motor.lock().unwrap().cita = None;
            return;
        }
        if d.cargada.as_ref() == Some(&ruta) {
            let Some(c) = d.buscar(&ruta).cloned() else {
                d.siguiente = None;
                d.cargada = None;
                return;
            };
            let popurri = d.loca.is_some() && d.ajustes.loca.corte > 0;
            let inicio = c.a.inicio as f64;
            // Si se va a cortar pronto, se entra directo a la parte buena.
            let dura = if d.abre_loca { mezcla.min(CORTE_RAPIDO) } else { mezcla };
            let cue = if popurri { (c.a.climax as f64 - dura).max(inicio) } else { inicio };
            let mut m = motor.lock().unwrap();
            if !suena || d.sin_esperar {
                m.entrar(cue, mezcla);
                drop(m);
                anotar(&mut d, c);
            } else if cita.is_none_or(|x| d.mezclar_ya && !x.pedida) {
                m.citar(&c, cue, mezcla, limite, d.mezclar_ya);
            }
            return;
        }
        // Cambió lo que sigue: la mezcla programada era para otra canción.
        motor.lock().unwrap().cita = None;
        ruta
    };

    // Leer el archivo toma un momento: se hace sin bloquear nada.
    let resultado = std::panic::catch_unwind(|| Pista::cargar(Path::new(&por_cargar)))
        .unwrap_or_else(|_| Err("archivo dañado".into()));
    let mut d = dj.lock().unwrap();
    match (resultado, d.buscar(&por_cargar).cloned()) {
        (Ok(p), Some(c)) => {
            let viejo = motor.lock().unwrap().cargar(c, Arc::new(p));
            d.cargada = Some(por_cargar);
            drop(d);
            drop(viejo);
        }
        (r, c) => {
            let titulo = c.map_or(por_cargar.clone(), |c| c.titulo.clone());
            let e = r.err().unwrap_or_else(|| "ya no está en la biblioteca".into());
            d.avisos.push(format!("Me salté «{titulo}»: {e}"));
            d.rotas.insert(por_cargar);
            d.siguiente = None;
        }
    }
}

/// Deja registrado que `c` acaba de entrar y piensa en la que sigue.
fn anotar(d: &mut Dj, c: Arc<Cancion>) {
    if let Some(l) = &mut d.loca
        && l.faltan.front().is_some_and(|r| *r == c.ruta)
    {
        l.faltan.pop_front();
    }
    if d.voto.as_ref().is_some_and(|v| v.0 == c.ruta) {
        d.voto = None;
    }
    d.ya_sonaron.insert(c.ruta.clone());
    if d.siguiente.as_ref().is_some_and(|s| s.0 == c.ruta) {
        d.siguiente = None;
    }
    d.sonando = Some(c);
    d.cargada = None;
    d.mezclar_ya = false;
    d.sin_esperar = false;
    d.abre_loca = false;
    d.recalcular();
    d.decidir();
}

pub fn correr(dj: Arc<Mutex<Dj>>, motor: Arc<Mutex<Motor>>) {
    std::thread::spawn(move || {
        for i in 0u64.. {
            paso(&dj, &motor, Local::now());
            if i % 20 == 0 {
                guardar(&dj);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

/// Todas las canciones que hay en unas carpetas o archivos, sin repetir rutas.
fn encontrar(rutas: &[PathBuf]) -> Vec<PathBuf> {
    let v: std::collections::BTreeSet<PathBuf> = rutas
        .iter()
        .flat_map(|r| walkdir::WalkDir::new(r).follow_links(true).into_iter().flatten())
        .map(|e| e.into_path())
        .filter(|p| {
            let oculto = p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"));
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase());
            !oculto && p.is_file() && ext.is_some_and(|e| EXTENSIONES.contains(&e.as_str()))
        })
        .map(|p| p.canonicalize().unwrap_or(p))
        .collect();
    v.into_iter().collect()
}

/// Busca música en carpetas o archivos y la analiza en segundo plano.
pub fn agregar(dj: Arc<Mutex<Dj>>, rutas: Vec<PathBuf>) {
    std::thread::spawn(move || {
        let r = incorporar(&dj, &rutas, |_, _| {});
        let mut d = dj.lock().unwrap();
        if r.nuevas == 0 && r.total == 0 {
            d.avisos.push("No encontré canciones ahí.".into());
        } else if r.nuevas == 0 {
            d.avisos.push("Todo eso ya estaba en tu música.".into());
        } else if r.copias > 0 {
            let s = if r.copias == 1 { "una canción repetida".into() } else { format!("{} canciones repetidas", r.copias) };
            d.avisos.push(format!("Dejé por fuera {s}."));
        }
    });
}

/// La carpeta de la hora loca: sus canciones forman la lista. Las que ya estaban en la
/// biblioteca (porque es una subcarpeta, o porque son copias) se usan sin duplicarlas.
pub fn carpeta_loca(dj: Arc<Mutex<Dj>>, carpeta: PathBuf) {
    std::thread::spawn(move || {
        let carpeta = carpeta.canonicalize().unwrap_or(carpeta);
        {
            let mut d = dj.lock().unwrap();
            d.quitar_carpeta_loca();
            d.ajustes.loca.carpeta = Some(carpeta.to_string_lossy().into_owned());
        }
        let r = incorporar(&dj, std::slice::from_ref(&carpeta), |d, ruta| d.poner_de_carpeta(ruta));
        let mut d = dj.lock().unwrap();
        let orden = sugerir::ordenar(d.ajustes.loca.lista.iter().filter_map(|r| d.buscar(r)).map(|c| c.as_ref()).collect());
        d.ajustes.loca.lista = orden;
        d.guardar_ajustes = true;
        if r.total == 0 {
            d.avisos.push("Esa carpeta no tiene canciones.".into());
        }
    });
}

/// Al abrir la app: trae a la lista lo que se haya copiado en la carpeta desde la última vez.
/// Lo que ya se conocía no se toca, para respetar lo que la persona quitó de la lista.
pub fn revisar_carpeta_loca(dj: Arc<Mutex<Dj>>) {
    std::thread::spawn(move || {
        let Some(c) = dj.lock().unwrap().ajustes.loca.carpeta.clone().map(PathBuf::from) else { return };
        let conocidas: HashSet<String> = dj.lock().unwrap().biblioteca.iter().map(|c| c.ruta.clone()).collect();
        incorporar(&dj, &[c], |d, ruta| {
            if !conocidas.contains(ruta) {
                d.poner_de_carpeta(ruta);
            }
        });
    });
}

struct Incorporadas {
    total: usize,
    nuevas: usize,
    copias: usize,
}

/// Analiza lo que falte y llama a `cada` con la ruta de cada canción ya en la biblioteca.
fn incorporar(dj: &Mutex<Dj>, rutas: &[PathBuf], cada: impl Fn(&mut Dj, &str) + Sync) -> Incorporadas {
    let halladas = encontrar(rutas);
    let biblioteca = dj.lock().unwrap().biblioteca.clone();
    let conocidas: HashMap<&str, &Arc<Cancion>> = biblioteca.iter().map(|c| (c.ruta.as_str(), c)).collect();
    let mut huellas: HashMap<u64, String> = HashMap::new();
    for c in &biblioteca {
        let p = Path::new(&c.ruta);
        if p.exists() {
            let h = if c.huella == 0 { analisis::huella(p) } else { c.huella };
            huellas.insert(h, c.ruta.clone());
        }
    }
    let mut r = Incorporadas { total: halladas.len(), nuevas: 0, copias: 0 };
    let (mut listas, mut nuevas) = (vec![], VecDeque::new());
    for p in halladas {
        let ruta = p.to_string_lossy().into_owned();
        if let Some(c) = conocidas.get(ruta.as_str())
            && c.version == analisis::VERSION
            && c.modificado == analisis::fecha_modificado(&p)
        {
            listas.push(ruta);
            continue;
        }
        let h = analisis::huella(&p);
        match huellas.get(&h) {
            Some(otra) if h != 0 && *otra != ruta => {
                r.copias += 1;
                listas.push(otra.clone());
            }
            _ => {
                huellas.insert(h, ruta);
                nuevas.push_back(p);
            }
        }
    }
    r.nuevas = nuevas.len();
    {
        let mut d = dj.lock().unwrap();
        for l in &listas {
            if d.buscar(l).is_some() {
                cada(&mut d, l);
            }
        }
        d.progreso.total += nuevas.len();
    }
    let cola = Mutex::new(nuevas);
    // Se deja un núcleo libre para que la música no se trabe mientras analiza.
    let hilos = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 4);
    std::thread::scope(|s| {
        for _ in 0..hilos {
            s.spawn(|| {
                loop {
                    let Some(p) = cola.lock().unwrap().pop_front() else { break };
                    let r = std::panic::catch_unwind(|| analisis::analizar_archivo(&p))
                        .unwrap_or_else(|_| Err("archivo dañado".into()));
                    let mut d = dj.lock().unwrap();
                    d.progreso.hechas += 1;
                    match r {
                        Ok(c) => {
                            let ruta = c.ruta.clone();
                            d.biblioteca.retain(|x| x.ruta != ruta);
                            d.biblioteca.push(Arc::new(c));
                            d.guardar_biblioteca = true;
                            d.revision += 1;
                            cada(&mut d, &ruta);
                        }
                        Err(e) => {
                            let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                            d.avisos.push(format!("No pude analizar «{n}»: {e}"));
                        }
                    }
                    if d.progreso.hechas == d.progreso.total {
                        d.progreso = Progreso::default();
                    }
                }
            });
        }
    });
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sugerir::pruebas::cancion;

    /// Crea WAV cortos de verdad para probar el recorrido completo sin tarjeta de sonido.
    fn fiesta(nombre: &str, datos: &[(&str, f32, f32)]) -> (Mutex<Dj>, Mutex<Motor>, Vec<String>) {
        let dir = std::env::temp_dir().join(format!("rumbix-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut dj = Dj {
            biblioteca: vec![],
            ajustes: Ajustes { mezcla: 5.0, ..Default::default() },
            progreso: Progreso::default(),
            sugerencias: vec![],
            sonando: None,
            siguiente: None,
            cargada: None,
            ya_sonaron: HashSet::new(),
            mezclar_ya: false,
            loca: None,
            proxima_loca: None,
            avisos: vec![],
            pista: HashMap::new(),
            voto: None,
            sin_esperar: false,
            abre_loca: false,
            guardar_pista: false,
            rotas: HashSet::new(),
            guardar_biblioteca: false,
            guardar_ajustes: false,
            revision: 0,
        };
        let mut rutas = vec![];
        for (n, bpm, energia) in datos {
            let ruta = dir.join(format!("{n}.wav"));
            let muestras = 8000u32 * 60;
            let mut b = Vec::new();
            b.extend(b"RIFF");
            b.extend((36 + muestras * 2).to_le_bytes());
            b.extend(b"WAVEfmt ");
            b.extend(16u32.to_le_bytes());
            b.extend([1, 0, 1, 0]);
            b.extend(8000u32.to_le_bytes());
            b.extend(16000u32.to_le_bytes());
            b.extend([2, 0, 16, 0]);
            b.extend(b"data");
            b.extend((muestras * 2).to_le_bytes());
            b.extend((0..muestras).flat_map(|i| ((i % 40) as i16 * 100).to_le_bytes()));
            std::fs::write(&ruta, b).unwrap();
            let r = ruta.to_string_lossy().into_owned();
            dj.biblioteca.push(Arc::new(cancion(&r, *bpm, 0, false, *energia)));
            rutas.push(r);
        }
        (Mutex::new(dj), Mutex::new(Motor::nuevo(8000)), rutas)
    }

    /// Avanza la fiesta `seg` segundos y devuelve qué fue sonando.
    fn avanzar(dj: &Mutex<Dj>, m: &Mutex<Motor>, reloj: &mut DateTime<Local>, seg: u32) -> Vec<String> {
        let mut orden: Vec<String> = vec![];
        for _ in 0..seg * 5 {
            paso(dj, m, *reloj);
            m.lock().unwrap().generar(&mut [[0.0; 2]; 1600]);
            *reloj += TimeDelta::milliseconds(200);
            if let Some(c) = &dj.lock().unwrap().sonando
                && orden.last() != Some(&c.ruta)
            {
                orden.push(c.ruta.clone());
            }
        }
        orden
    }

    #[test]
    fn el_automatico_encadena_por_ritmo() {
        let (dj, m, r) = fiesta("auto", &[("a", 120.0, 5.0), ("lejos", 140.0, 5.0), ("cerca", 121.0, 5.0)]);
        let mut t = Local::now();
        assert!(avanzar(&dj, &m, &mut t, 5).is_empty(), "no debe arrancar sola");
        dj.lock().unwrap().elegir(&r[0], true);
        let orden = avanzar(&dj, &m, &mut t, 150);
        assert_eq!(orden, [r[0].clone(), r[2].clone(), r[1].clone()]);
    }

    #[test]
    fn la_hora_loca_llega_sola_y_respeta_la_lista() {
        let (dj, m, r) = fiesta(
            "loca",
            &[("a", 120.0, 5.0), ("b", 121.0, 5.0), ("loca1", 95.0, 9.0), ("loca2", 100.0, 9.0)],
        );
        let mut t = Local::now();
        {
            let mut d = dj.lock().unwrap();
            d.ajustes.loca.lista = vec![r[3].clone(), r[2].clone()];
            d.ajustes.loca.corte = 15;
            d.ajustes.loca.dura_min = 1;
            d.proxima_loca = Some(t + TimeDelta::seconds(20));
            d.elegir(&r[0], true);
        }
        assert_eq!(avanzar(&dj, &m, &mut t, 19), [r[0].clone()]);
        // Mientras espera, no gasta las canciones reservadas.
        assert_eq!(dj.lock().unwrap().siguiente.as_ref().unwrap().0, r[1]);
        assert_eq!(avanzar(&dj, &m, &mut t, 14), [r[0].clone(), r[3].clone()]);
        assert_eq!(avanzar(&dj, &m, &mut t, 15), [r[3].clone(), r[2].clone()]);
        avanzar(&dj, &m, &mut t, 35);
        assert!(dj.lock().unwrap().loca.is_none(), "debe terminar al minuto");
        assert!(m.lock().unwrap().suena(), "la música sigue después");
    }

    #[test]
    fn la_hora_loca_entra_con_cruce_corto() {
        // Mismo ritmo: una mezcla normal duraría 16 golpes (8 s).
        let (dj, m, r) = fiesta("corta", &[("a", 120.0, 5.0), ("b", 120.0, 9.0), ("c", 120.0, 9.0)]);
        let mut t = Local::now();
        {
            let mut d = dj.lock().unwrap();
            d.ajustes.mezcla = 8.0;
            d.ajustes.loca.lista = vec![r[1].clone(), r[2].clone()];
            d.elegir(&r[0], true);
        }
        let dura = |t: &mut DateTime<Local>| {
            let mut n = 0;
            for _ in 0..200 {
                avanzar(&dj, &m, t, 1);
                match m.lock().unwrap().en_transicion() {
                    true => n += 1,
                    false if n > 0 => break,
                    false => {}
                }
            }
            n
        };
        avanzar(&dj, &m, &mut t, 5);
        dj.lock().unwrap().iniciar_loca(t);
        let primera = dura(&mut t);
        assert!((3..=5).contains(&primera), "{primera} s");
        assert_eq!(dj.lock().unwrap().sonando.as_ref().unwrap().ruta, r[1]);
        dj.lock().unwrap().mezclar_ya = true;
        let segunda = dura(&mut t);
        assert!(segunda >= 7, "las demás se mezclan normal: {segunda} s");
    }

    #[test]
    fn un_archivo_perdido_no_para_la_fiesta() {
        let (dj, m, r) = fiesta("rota", &[("a", 120.0, 5.0), ("borrada", 120.0, 5.0), ("c", 124.0, 5.0)]);
        std::fs::remove_file(&r[1]).unwrap();
        dj.lock().unwrap().elegir(&r[0], true);
        let mut t = Local::now();
        assert_eq!(avanzar(&dj, &m, &mut t, 70), [r[0].clone(), r[2].clone()]);
        assert_eq!(dj.lock().unwrap().avisos.len(), 1);
    }

    #[test]
    fn la_carpeta_loca_no_duplica() {
        let base = std::env::temp_dir().join(format!("rumbix-carpeta-{}", std::process::id()));
        let loca = base.join("Musicá Fiesta/Hora Loca");
        std::fs::create_dir_all(&loca).unwrap();
        // Tonos distintos de 12 s con un golpe cada medio segundo.
        let wav = |p: PathBuf, tono: f32| {
            let n = 11025u32 * 12;
            let mut b = b"RIFF".to_vec();
            b.extend((36 + n * 2).to_le_bytes());
            b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
            b.extend(11025u32.to_le_bytes());
            b.extend(22050u32.to_le_bytes());
            b.extend(b"\x02\0\x10\0data");
            b.extend((n * 2).to_le_bytes());
            b.extend((0..n).flat_map(|i| {
                let t = i as f32 / 11025.0;
                let x = (t * tono * 6.283).sin() * (1.0 - (t % 0.5) * 1.8);
                ((x * 12000.0) as i16).to_le_bytes()
            }));
            std::fs::write(p, b).unwrap();
        };
        let fiesta_dir = base.join("Musicá Fiesta");
        wav(fiesta_dir.join("uno.wav"), 300.0);
        wav(fiesta_dir.join("dos.wav"), 400.0);
        wav(loca.join("tres.wav"), 500.0);
        std::fs::copy(fiesta_dir.join("dos.wav"), loca.join("dos copia.wav")).unwrap();

        let (dj, _, _) = fiesta("carpeta", &[]);
        let dj = Arc::new(dj);
        let esperar = |que: &dyn Fn(&Dj) -> bool| {
            for _ in 0..400 {
                if que(&dj.lock().unwrap()) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            panic!("no terminó");
        };
        // Se agrega la carpeta grande, que ya trae adentro la de la hora loca.
        agregar(dj.clone(), vec![fiesta_dir.clone()]);
        esperar(&|d| !d.avisos.is_empty());
        assert_eq!(dj.lock().unwrap().biblioteca.len(), 3, "la copia no cuenta");
        // Ahora se escoge la subcarpeta: nada nuevo en la biblioteca, dos en la lista.
        carpeta_loca(dj.clone(), loca.clone());
        esperar(&|d| d.ajustes.loca.lista.len() == 2);
        std::thread::sleep(Duration::from_millis(200));
        {
            let d = dj.lock().unwrap();
            assert_eq!((d.biblioteca.len(), d.ajustes.loca.lista.len()), (3, 2));
        }
        // Se quita una a mano y se copia otra en la carpeta: al volver a abrir solo entra la nueva.
        dj.lock().unwrap().ajustes.loca.lista.remove(0);
        wav(loca.join("cuatro.wav"), 600.0);
        revisar_carpeta_loca(dj.clone());
        esperar(&|d| d.biblioteca.len() == 4);
        std::thread::sleep(Duration::from_millis(200));
        let mut d = dj.lock().unwrap();
        assert_eq!(d.ajustes.loca.lista.len(), 2);
        assert!(d.ajustes.loca.lista[1].ends_with("cuatro.wav"));
        d.quitar_carpeta_loca();
        assert!(d.ajustes.loca.lista.is_empty() && d.biblioteca.len() == 4);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn los_votos_se_corrigen() {
        let (dj, _, r) = fiesta("votos", &[("a", 120.0, 5.0), ("b", 120.0, 5.0)]);
        let mut d = dj.into_inner().unwrap();
        let v = |d: &Dj| (d.votos(&r[0]).prende, d.votos(&r[0]).enfria);
        d.votar(&r[0], true);
        assert_eq!(v(&d), (1, 0));
        d.votar(&r[0], false);
        assert_eq!(v(&d), (0, 1));
        d.votar(&r[0], false);
        assert_eq!(v(&d), (0, 0));
        d.votar(&r[1], true);
        d.votar(&r[0], true);
        assert_eq!((v(&d), d.votos(&r[1]).prende), ((1, 0), 1));
        assert_eq!(d.mas_prendidas(5).len(), 2);
    }

    #[test]
    fn mezclar_ya_espera_la_frase_o_entra_de_una() {
        use crate::analisis::Frase;
        let (dj, m, r) = fiesta("frase", &[("a", 120.0, 5.0), ("b", 120.0, 5.0)]);
        let mut t = Local::now();
        for c in &mut dj.lock().unwrap().biblioteca {
            Arc::make_mut(c).a.frases = (0..7).map(|k| Frase { t: k as f32 * 8.0, fuerza: 0.5 }).collect();
        }
        dj.lock().unwrap().elegir(&r[0], true);
        avanzar(&dj, &m, &mut t, 10);
        dj.lock().unwrap().mezclar_ya = true;
        // La frase empieza en el segundo 16.
        assert_eq!(avanzar(&dj, &m, &mut t, 5), [r[0].clone()]);
        assert_eq!(avanzar(&dj, &m, &mut t, 2).last(), Some(&r[1]));
        avanzar(&dj, &m, &mut t, 9);
        {
            let mut d = dj.lock().unwrap();
            d.elegir(&r[0], true);
            d.sin_esperar = true;
        }
        assert_eq!(avanzar(&dj, &m, &mut t, 1).last(), Some(&r[0]));
    }

    #[test]
    fn proxima_pasa_a_manana() {
        let ahora = Local::now();
        let hace_poco = ahora - TimeDelta::minutes(5);
        use chrono::Timelike;
        let p = proxima(ahora, hace_poco.hour(), hace_poco.minute()).unwrap();
        assert!(p > ahora && p - ahora < TimeDelta::hours(26));
    }
}
