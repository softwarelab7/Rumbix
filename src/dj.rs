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
use crate::fiesta::{self, Extra, Perfil, Retomar};
use crate::grabar;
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
    /// Géneros corregidos a mano, por artista.
    pub generos: HashMap<String, String>,
    /// Carpetas agregadas: lo que se copie en ellas entra solo.
    pub carpetas: Vec<String>,
    /// Lo que la persona quitó de la biblioteca, para no traerlo otra vez.
    pub quitadas: HashSet<String>,
    pub voces: Vec<Voz>,
    /// Control desde el teléfono: si está prendido y la clave de su dirección.
    pub control: bool,
    pub clave: String,
    /// Los invitados pueden pedir canciones, y la clave de su página.
    pub pedidos: bool,
    pub clave_pedidos: String,
    pub perfiles: Vec<Perfil>,
    /// El perfil que se está usando.
    pub perfil: String,
    /// Carpetas de donde sale la música hoy. Vacío: de todas.
    pub musica: Vec<String>,
    /// Tarjeta donde están los audífonos.
    pub audifonos: Option<String>,
    /// Hora de acabar la fiesta, y la canción escogida para despedirla.
    pub cierre: Option<i64>,
    pub ultima: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HoraLoca {
    pub programada: bool,
    pub hora: u32,
    pub minuto: u32,
    /// 0 = lo que dure la lista.
    pub dura_min: u32,
    /// Segundos por canción; 0 = canción completa.
    pub corte: u32,
    pub lista: Vec<String>,
    /// Carpeta elegida para la hora loca y las canciones que llegaron por ella.
    pub carpeta: Option<String>,
    pub de_carpeta: Vec<String>,
    /// Archivos de la carpeta que ya se tuvieron en cuenta: lo que se quite de la lista no vuelve solo.
    pub vistas: HashSet<String>,
    /// Rumbix mete efectos solo durante la hora loca.
    pub anima: bool,
}

/// Un audio de la persona para lanzar en la fiesta: su voz, un grito, un saludo.
#[derive(Clone, Serialize, Deserialize)]
pub struct Voz {
    pub nombre: String,
    pub ruta: String,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            automatico: true,
            rumbo: Rumbo::Mantener,
            mezcla: 10.0,
            volumen: 0.9,
            loca: HoraLoca::default(),
            generos: HashMap::new(),
            carpetas: vec![],
            quitadas: HashSet::new(),
            voces: vec![],
            control: false,
            clave: String::new(),
            pedidos: false,
            clave_pedidos: String::new(),
            perfiles: fiesta::perfiles_de_fabrica(),
            perfil: String::new(),
            musica: vec![],
            audifonos: None,
            cierre: None,
            ultima: None,
        }
    }
}

impl Default for HoraLoca {
    fn default() -> Self {
        Self { programada: false, hora: 0, minuto: 0, dura_min: 60, corte: 90, lista: vec![], carpeta: None, de_carpeta: vec![], vistas: HashSet::new(), anima: true }
    }
}

/// Lo que ya sonó en esta fiesta. Se guarda, para que cerrar la app no haga repetir.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Noche {
    /// Canción → en qué puesto sonó.
    pub sonaron: HashMap<String, u32>,
    pub turno: u32,
    /// Hora de la última canción, en segundos.
    pub ultima: i64,
}

/// Con tantas horas sin música, lo que siga ya es otra fiesta.
const OTRA_FIESTA: i64 = 8 * 3600;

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
    pub noche: Noche,
    pub extra: Extra,
    guardar_noche: bool,
    voces_listas: HashMap<String, Arc<Pista>>,
    /// Lo que la persona puso en la línea de la noche, después de la siguiente.
    pub fila: Vec<String>,
    /// Las que la persona no quiso cuando Rumbix las propuso. Hoy no se vuelven a proponer.
    pub(crate) saltadas: HashSet<String>,
    /// Último pronóstico y con qué datos se hizo, para no repetir la cuenta en cada pedido.
    pronostico: (String, Vec<String>),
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
    pub(crate) rotas: HashSet<String>,
    guardar_biblioteca: bool,
    pub guardar_ajustes: bool,
    /// Cambia cuando hay algo nuevo que mostrar en la biblioteca.
    pub revision: u64,
}

pub(crate) fn carpeta_datos() -> PathBuf {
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
    // Se espera a que llegue al disco: si se va la luz, queda lo viejo o lo nuevo, nunca un archivo vacío.
    let mut f = std::fs::File::create(&tmp)?;
    std::io::Write::write_all(&mut f, texto.as_bytes())?;
    f.sync_all()?;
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
            noche: leer::<Noche>("noche.json")
                .filter(|n| Local::now().timestamp() - n.ultima < OTRA_FIESTA)
                .unwrap_or_default(),
            extra: Extra::default(),
            guardar_noche: false,
            voces_listas: HashMap::new(),
            fila: vec![],
            saltadas: HashSet::new(),
            pronostico: Default::default(),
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
        let ya = Local::now().timestamp();
        dj.extra.ahora = ya;
        dj.extra.retomar = leer::<Retomar>("retomar.json").filter(|r| ya - r.cuando < OTRA_FIESTA && dj.buscar(&r.sonando).is_some());
        // Una hora de cierre de otra noche ya no cuenta.
        if dj.ajustes.cierre.is_some_and(|c| c < ya) {
            dj.ajustes.cierre = None;
        }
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
        self.saltadas.remove(ruta);
        self.fila.retain(|r| r != ruta);
        self.siguiente = Some((ruta.to_string(), true));
        self.mezclar_ya |= ya;
    }

    /// Lo que sigue, en el orden que lo dejó la persona en la línea de la noche.
    /// Lo que no se nombre lo escoge Rumbix después.
    pub fn poner_fila(&mut self, rutas: Vec<String>) {
        let mut v: Vec<String> = vec![];
        for r in rutas {
            if self.buscar(&r).is_some() && !v.contains(&r) && self.sonando.as_ref().is_none_or(|c| c.ruta != r) {
                self.rotas.remove(&r);
                v.push(r);
            }
        }
        self.siguiente = None;
        if let Some(l) = &mut self.loca {
            l.faltan.retain(|r| !v.contains(r));
            for r in v.iter().rev() {
                l.faltan.push_front(r.clone());
            }
            self.fila.clear();
        } else {
            self.fila = v;
        }
        self.recalcular();
        self.decidir();
    }

    /// Quita una canción de lo que viene.
    pub fn quitar_de_fila(&mut self, ruta: &str) {
        let suya = self.fila.iter().any(|r| r == ruta) || self.siguiente.as_ref().is_some_and(|s| s.1 && s.0 == ruta);
        self.fila.retain(|r| r != ruta);
        if let Some(l) = &mut self.loca {
            l.faltan.retain(|r| r != ruta);
        } else if !suya {
            self.saltadas.insert(ruta.to_string());
        }
        if self.siguiente.as_ref().is_some_and(|s| s.0 == ruta) {
            self.siguiente = None;
            self.mezclar_ya = false;
        }
        self.recalcular();
        self.decidir();
    }

    /// Las próximas `n`: la siguiente, lo que puso la persona y, de ahí en adelante,
    /// lo que Rumbix escogería si nada cambia.
    pub fn que_viene(&mut self, n: usize) -> Vec<String> {
        let Some(actual) = self.sonando.clone() else { return vec![] };
        let clave = format!(
            "{n} {} {:?} {:?} {:?} {:?} {} {} {} {:?} {:?}",
            actual.ruta,
            self.siguiente,
            self.fila,
            self.rumbo(),
            self.loca.as_ref().map(|l| &l.faltan),
            self.noche.sonaron.len(),
            self.revision,
            self.ajustes.automatico,
            (self.saltadas.len(), &self.ajustes.musica),
            self.falta_cierre().map(|f| (((f - self.extra.resta) / 20.0) as i64, &self.ajustes.ultima, &self.extra.ultima_puesta))
        );
        if self.pronostico.0 == clave {
            return self.pronostico.1.clone();
        }
        let mut v: Vec<String> = vec![];
        let fijas = self.siguiente.iter().map(|s| &s.0).chain(self.loca.iter().flat_map(|l| &l.faltan)).chain(&self.fila);
        for r in fijas {
            if v.len() < n && !v.contains(r) && *r != actual.ruta && self.buscar(r).is_some() {
                v.push(r.clone());
            }
        }
        let reservadas: HashSet<&String> =
            if self.loca.is_none() { self.ajustes.loca.lista.iter().collect() } else { HashSet::new() };
        // Con hora de cierre: cuánto queda después de las que ya están puestas.
        let falta = |v: &[String]| self.falta_cierre().map(|f| f - self.extra.resta - v.iter().map(|r| self.aporta(r)).sum::<f64>());
        while v.len() < n && (self.ajustes.automatico || self.loca.is_some()) {
            let ultima = v.last().and_then(|r| self.buscar(r)).unwrap_or(&actual);
            let ya: Vec<&Cancion> = v.iter().filter_map(|r| self.buscar(r)).map(|c| c.as_ref()).chain([actual.as_ref()]).collect();
            let otra = sugerir::sugerir(
                ultima,
                self.biblioteca.iter().map(|c| c.as_ref()).filter(|c| c.falla.is_none() && !ya.iter().any(|y| sugerir::misma(y, c))),
                if falta(&v).is_some_and(|f| f < 2400.0) && self.loca.is_none() && self.ajustes.rumbo != Rumbo::Comida { Rumbo::Calmar } else { self.rumbo() },
                |r| {
                    !self.rotas.contains(r)
                        && !self.noche.sonaron.contains_key(r)
                        && !self.saltadas.contains(r)
                        && self.es_de_hoy(r)
                        && !reservadas.iter().any(|x| *x == r)
                        && !v.iter().any(|x| x == r)
                },
                |r| self.votos(r),
                1,
            );
            let Some(s) = otra.into_iter().next() else { break };
            v.push(s.ruta);
        }
        if Some(&actual.ruta) == self.extra.ultima_puesta.as_ref() {
            v.truncate(self.siguiente.iter().filter(|s| s.1).count());
        } else if self.ajustes.cierre.is_some()
            && let Some(i) = (0..v.len()).find(|&i| falta(&v[..i]).is_some_and(|f| self.toca_cerrar(f, &v[i])))
        {
            let ultima = self.ajustes.ultima.clone().filter(|u| self.buscar(u).is_some() && *u != actual.ruta).unwrap_or(v[i].clone());
            v.truncate(i);
            v.retain(|r| *r != ultima);
            v.push(ultima);
        }
        self.pronostico = (clave, v.clone());
        v
    }

    /// Las últimas `n` que sonaron, de la más vieja a la más nueva, sin contar la actual.
    pub fn sonaron_antes(&self, n: usize) -> Vec<String> {
        let mut v: Vec<(&u32, &String)> = self.noche.sonaron.iter().map(|(r, t)| (t, r)).collect();
        v.sort();
        v.dedup_by_key(|x| *x.0);
        let actual = self.sonando.as_ref().and_then(|c| self.noche.sonaron.get(&c.ruta)).copied();
        v.retain(|x| Some(*x.0) != actual && self.buscar(x.1).is_some());
        v.split_off(v.len().saturating_sub(n)).into_iter().map(|x| x.1.clone()).collect()
    }

    /// El botón de empezar, pausar y seguir.
    pub fn alternar(&mut self, motor: &Mutex<Motor>, pausado: bool) {
        if self.extra.cerrada {
            // ¡Una más! Después del cierre, vuelve a arrancar.
            self.extra.cerrada = false;
            self.extra.ultima_puesta = None;
            self.mezclar_ya = true;
            motor.lock().unwrap().pausado = false;
            self.recalcular();
            return self.decidir();
        }
        if self.sonando.is_some() {
            motor.lock().unwrap().pausado = !pausado;
            return;
        }
        // Primer "play": arranca con lo elegido o con algo suave de la biblioteca.
        if self.siguiente.is_none()
            && let Some(c) = self.biblioteca.iter().min_by(|a, b| {
                let p = |c: &Cancion| (self.ajustes.loca.lista.contains(&c.ruta) || !self.es_de_hoy(&c.ruta), c.a.energia);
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
        self.fila.clear();
        self.mezclar_ya = false;
        self.sin_esperar = false;
        self.recalcular();
        self.decidir();
    }

    pub fn iniciar_loca(&mut self, ahora: DateTime<Local>) {
        let l = &self.ajustes.loca;
        let sirven = |repetir: bool| -> VecDeque<String> {
            let v = l.lista.iter().filter(|r| !self.rotas.contains(*r));
            v.filter(|r| repetir || !self.noche.sonaron.contains_key(*r)).cloned().collect()
        };
        let mut faltan = sirven(false);
        if faltan.is_empty() {
            faltan = sirven(true);
        }
        let dura = match l.dura_min {
            0 => TimeDelta::seconds(self.dura_lista(faltan.iter()).max(300.0) as i64),
            m => TimeDelta::minutes(m as i64),
        };
        self.loca = Some(LocaActiva { fin: ahora + dura, faltan });
        self.siguiente = None;
        self.mezclar_ya = true;
        self.abre_loca = true;
        // Fue una sola vez: no se repite mañana sin que la persona la vuelva a programar.
        self.ajustes.loca.programada = false;
        self.proxima_loca = None;
        self.guardar_ajustes = true;
        self.recalcular();
    }

    /// Segundos que alcanza a sonar una lista, con el tiempo por canción escogido.
    /// La pantalla hace la misma cuenta en `duraLista`.
    pub fn dura_lista<'a>(&self, v: impl Iterator<Item = &'a String>) -> f64 {
        let corte = match self.ajustes.loca.corte {
            0 => f64::MAX,
            c => c as f64,
        };
        v.filter_map(|r| self.buscar(r)).map(|c| (c.duracion as f64 - CORTE_RAPIDO).clamp(10.0, corte.max(10.0))).sum()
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

    /// Una canción cambió de carpeta (`nueva`) o ya no existe (`None`).
    fn mudar(&mut self, vieja: &str, nueva: Option<&str>) {
        // Lo que está sonando o por entrar no se toca: se hace en una próxima vuelta.
        if self.sonando.as_ref().is_some_and(|c| c.ruta == vieja) || self.cargada.as_deref() == Some(vieja) {
            return;
        }
        let Some(i) = self.biblioteca.iter().position(|c| c.ruta == vieja) else { return };
        let c = self.biblioteca.remove(i);
        let l = &mut self.ajustes.loca;
        let de_carpeta = l.de_carpeta.iter().any(|r| r == vieja);
        l.de_carpeta.retain(|r| r != vieja);
        match nueva {
            Some(n) => {
                if !self.biblioteca.iter().any(|c| c.ruta == n) {
                    let mut c = (*c).clone();
                    c.ruta = n.to_string();
                    c.modificado = analisis::fecha_modificado(Path::new(n));
                    self.biblioteca.push(Arc::new(c));
                }
                // Si salió de la carpeta de la hora loca, sale de la lista; si la pusieron a mano, sigue.
                let sigue = !de_carpeta || l.carpeta.as_ref().is_some_and(|c| Path::new(n).starts_with(c));
                if !sigue || l.lista.iter().any(|r| r == n) {
                    l.lista.retain(|r| r != vieja);
                } else if let Some(r) = l.lista.iter_mut().find(|r| *r == vieja) {
                    *r = n.to_string();
                    if de_carpeta {
                        l.de_carpeta.push(n.to_string());
                    }
                }
                if let Some(v) = self.pista.remove(vieja) {
                    let x = self.pista.entry(n.to_string()).or_default();
                    x.prende += v.prende;
                    x.enfria += v.enfria;
                    self.guardar_pista = true;
                }
                if let Some(t) = self.noche.sonaron.remove(vieja) {
                    self.noche.sonaron.insert(n.to_string(), t);
                    self.guardar_noche = true;
                }
                if let Some(g) = self.ajustes.generos.remove(vieja) {
                    self.ajustes.generos.insert(n.to_string(), g);
                }
            }
            None => l.lista.retain(|r| r != vieja),
        }
        match nueva {
            Some(n) => self.fila.iter_mut().filter(|r| *r == vieja).for_each(|r| *r = n.to_string()),
            None => self.fila.retain(|r| r != vieja),
        }
        if let Some(l) = &mut self.loca {
            match nueva {
                Some(n) => l.faltan.iter_mut().filter(|r| *r == vieja).for_each(|r| *r = n.to_string()),
                None => l.faltan.retain(|r| r != vieja),
            }
        }
        if let Some((r, mano)) = self.siguiente.take_if(|s| s.0 == vieja) {
            let _ = r;
            self.siguiente = nueva.map(|n| (n.to_string(), mano));
        }
        self.rotas.remove(vieja);
        self.guardar_biblioteca = true;
        self.guardar_ajustes = true;
        self.revision += 1;
        self.recalcular();
        self.decidir();
    }

    /// Deja de usar la carpeta: salen las canciones que llegaron por ella, no las elegidas a mano.
    pub fn quitar_carpeta_loca(&mut self) {
        let l = &mut self.ajustes.loca;
        l.carpeta = None;
        l.vistas.clear();
        let de: HashSet<String> = l.de_carpeta.drain(..).collect();
        l.lista.retain(|r| !de.contains(r));
        self.guardar_ajustes = true;
    }

    /// Marca que sonó, con las otras copias de la misma canción (mismo título y artista).
    fn marcar_sonada(&mut self, c: &Cancion, ahora: DateTime<Local>) {
        let n = &mut self.noche;
        let quedan = self.biblioteca.iter().any(|x| !n.sonaron.contains_key(&x.ruta) && !self.rotas.contains(&x.ruta));
        // Otra fiesta, o ya sonó todo y se está repitiendo: empieza una vuelta nueva.
        if ahora.timestamp() - n.ultima >= OTRA_FIESTA || (!quedan && n.sonaron.contains_key(&c.ruta)) {
            n.sonaron.clear();
            self.saltadas.clear();
        }
        n.ultima = ahora.timestamp();
        n.turno += 1;
        let igual = |x: &Cancion| {
            !c.artista.is_empty()
                && x.titulo.to_lowercase() == c.titulo.to_lowercase()
                && x.artista.to_lowercase() == c.artista.to_lowercase()
        };
        for x in self.biblioteca.iter().filter(|x| igual(x)) {
            n.sonaron.insert(x.ruta.clone(), n.turno);
        }
        n.sonaron.insert(c.ruta.clone(), n.turno);
        self.guardar_noche = true;
    }

    /// Permite que vuelva a sonar una canción, o todas si no se dice cuál.
    pub fn olvidar_sonadas(&mut self, ruta: Option<&str>) {
        match ruta {
            Some(r) => drop(self.noche.sonaron.remove(r)),
            None => self.noche.sonaron.clear(),
        }
        // La que está sonando sí cuenta.
        if let Some(c) = &self.sonando {
            self.noche.sonaron.insert(c.ruta.clone(), self.noche.turno);
        }
        self.guardar_noche = true;
        self.recalcular();
        self.decidir();
    }

    /// Corrige el género de todo un artista. Vacío = volver a lo que diga el archivo.
    pub fn poner_genero(&mut self, ruta: &str, genero: &str) {
        let Some(c) = self.buscar(ruta).cloned() else { return };
        let k = crate::genero::clave(&c);
        match genero.trim() {
            "" => drop(self.ajustes.generos.remove(&k)),
            g => drop(self.ajustes.generos.insert(k, g.chars().take(24).collect())),
        }
        self.guardar_ajustes = true;
        self.revision += 1;
    }

    pub fn quitar(&mut self, ruta: &str) {
        self.ajustes.quitadas.insert(ruta.to_string());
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
        match self.ajustes.rumbo {
            _ if self.loca.is_some() => Rumbo::Tope,
            Rumbo::Mantener | Rumbo::Subir if self.va_bajando() => Rumbo::Calmar,
            Rumbo::Mantener if self.extra.subiendo > 0 => Rumbo::Subir,
            r => r,
        }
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
        // Si toca repetir, que sea de lo que sonó hace más rato.
        let hace_poco = self.noche.turno.saturating_sub(self.noche.sonaron.len() as u32 / 2);
        let calcular = |repetir: bool| {
            sugerir::sugerir(
                &actual,
                // Las dañadas solo suenan si alguien las pide, o si no queda nada más.
                self.biblioteca.iter().map(|c| c.as_ref()).filter(|c| c.falla.is_none()),
                rumbo,
                |r| {
                    !self.rotas.contains(r)
                        && !self.saltadas.contains(r)
                        && self.es_de_hoy(r)
                        && !reservadas.iter().any(|x| *x == r)
                        && match self.noche.sonaron.get(r) {
                            Some(puesto) => repetir && *puesto <= hace_poco,
                            None => true,
                        }
                },
                |r| self.votos(r),
                4,
            )
        };
        let mut s = calcular(false);
        if s.is_empty() {
            // Ya sonó todo: se permite repetir antes que dejar la fiesta en silencio.
            s = calcular(true);
        }
        if s.is_empty() {
            // Queda tan poca música que toca echar mano de todo.
            s = sugerir::sugerir(
                &actual,
                self.biblioteca.iter().map(|c| c.as_ref()),
                rumbo,
                |r| !self.rotas.contains(r),
                |r| self.votos(r),
                3,
            );
        }
        self.sugerencias = s;
    }

    /// Decide qué canción sigue: lo que eligió la persona, la lista loca, o la mejor sugerencia.
    pub(crate) fn decidir(&mut self) {
        if let Some((_, true)) = self.siguiente {
            return;
        }
        if let Some(c) = &self.sonando {
            // Suena la de despedida: no viene nada más, a menos que la persona ponga otra.
            if self.extra.cerrada || Some(&c.ruta) == self.extra.ultima_puesta.as_ref() {
                self.siguiente = None;
                return;
            }
            if let Some(f) = self.falta_cierre() {
                if self.siguiente.as_ref().is_some_and(|s| Some(&s.0) == self.extra.ultima_puesta.as_ref()) {
                    return;
                }
                let quedan = f - self.extra.resta;
                let mejor = self.sugerencias.first().map(|s| s.ruta.clone());
                let elegida = self.ajustes.ultima.clone().filter(|u| self.buscar(u).is_some() && !self.rotas.contains(u) && *u != c.ruta);
                if self.extra.resta > 0.0
                    && let Some(cual) = elegida.clone().or(mejor)
                    && self.toca_cerrar(quedan, &cual)
                {
                    // Si ya casi es la hora y nadie escogió despedida, la que suena es la última.
                    if elegida.is_none() && quedan < 60.0 {
                        self.extra.ultima_puesta = Some(c.ruta.clone());
                        self.siguiente = None;
                        return;
                    }
                    self.extra.ultima_puesta = Some(cual.clone());
                    self.siguiente = Some((cual, false));
                    return;
                }
            }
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
        while self.fila.first().is_some_and(|r| self.rotas.contains(r) || self.buscar(r).is_none()) {
            self.fila.remove(0);
        }
        if !self.fila.is_empty() {
            self.siguiente = Some((self.fila.remove(0), true));
            return;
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
    let (b, a, p, n, foto) = {
        let mut d = dj.lock().unwrap();
        // Cada pocos segundos se anota por dónde va la noche.
        let toca = (d.extra.ahora - d.extra.guardado).abs() >= 5;
        let foto = if toca && !d.extra.cerrada { d.foto() } else { None };
        if foto.is_some() {
            d.extra.guardado = d.extra.ahora;
        }
        let b = d.guardar_biblioteca.then(|| d.biblioteca.clone());
        let a = d.guardar_ajustes.then(|| d.ajustes.clone());
        let p = d.guardar_pista.then(|| d.pista.clone());
        let n = d.guardar_noche.then(|| d.noche.clone());
        d.guardar_noche = false;
        d.guardar_pista = false;
        d.guardar_biblioteca = false;
        d.guardar_ajustes = false;
        (b, a, p, n, foto)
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
    if let Some(n) = n {
        errores.extend(escribir("noche.json", &serde_json::to_string(&n).unwrap()).err());
    }
    if let Some(f) = foto {
        errores.extend(escribir("retomar.json", &serde_json::to_string(&f).unwrap()).err());
    }
    for e in errores {
        dj.lock().unwrap().avisos.push(format!("No pude guardar los datos: {e}"));
    }
}

/// Un paso del DJ. Se llama varias veces por segundo.
pub fn paso(dj: &Mutex<Dj>, motor: &Mutex<Motor>, ahora: DateTime<Local>) {
    let por_cargar = {
        let mut d = dj.lock().unwrap();
        {
            let m = motor.lock().unwrap();
            let k = &m.decks[m.activo];
            let fin = k.cancion.as_ref().map_or(0.0, |c| c.a.fin as f64);
            d.extra.ahora = ahora.timestamp();
            d.extra.seg = k.segundos();
            d.extra.resta = if m.suena() { ((fin - k.segundos()) / k.velocidad.max(0.5)).max(0.0) } else { 0.0 };
            // Terminó la última: la fiesta se acabó.
            let ultima = d.sonando.as_ref().is_some_and(|c| Some(&c.ruta) == d.extra.ultima_puesta.as_ref());
            if ultima && !m.suena() && !d.extra.cerrada {
                d.extra.cerrada = true;
                d.ajustes.cierre = None;
                d.ajustes.ultima = None;
                d.guardar_ajustes = true;
                let _ = std::fs::remove_file(carpeta_datos().join("retomar.json"));
            }
        }
        // La mezcla programada arranca dentro del motor, en el instante exacto; aquí se anota.
        let entrada = {
            let mut m = motor.lock().unwrap();
            let c = m.decks[m.activo].cancion.clone();
            std::mem::take(&mut m.entro).then_some(c).flatten()
        };
        if let Some(c) = entrada {
            if d.abre_loca && d.ajustes.loca.anima {
                let mut m = motor.lock().unwrap();
                m.efecto("bombazo");
                m.efecto("corneta");
            }
            anotar(&mut d, c, ahora);
        }
        motor.lock().unwrap().anima = d.loca.is_some() && d.ajustes.loca.anima;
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
            m.fondo = d.volumen_de_fondo();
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
            let guardado = d.extra.desde.take_if(|x| x.0 == ruta && !suena).map(|x| x.1);
            let cue = if let Some(s) = guardado {
                s
            } else if popurri { (c.a.climax as f64 - dura).max(inicio) } else { inicio };
            let mut m = motor.lock().unwrap();
            if !suena || d.sin_esperar {
                m.entrar(cue, mezcla);
                drop(m);
                anotar(&mut d, c, ahora);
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
fn anotar(d: &mut Dj, c: Arc<Cancion>, ahora: DateTime<Local>) {
    if let Some(l) = &mut d.loca
    {
        l.faltan.retain(|r| *r != c.ruta);
    }
    if d.voto.as_ref().is_some_and(|v| v.0 == c.ruta) {
        d.voto = None;
    }
    // Pusieron otra después de la última: la fiesta sigue.
    if d.extra.cerrada || d.extra.ultima_puesta.as_ref().is_some_and(|u| *u != c.ruta) {
        d.extra.ultima_puesta = None;
        d.extra.cerrada = false;
    }
    d.extra.retomar = None;
    d.fila.retain(|r| *r != c.ruta);
    d.marcar_sonada(&c, ahora);
    d.cumplir_pedido(&c.ruta);
    d.extra.subiendo = if c.a.energia >= 6.0 { 0 } else { d.extra.subiendo.saturating_sub(1) };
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

/// Lanza un audio de la persona encima de la música. Máximo 20 segundos.
pub fn tocar_voz(dj: Arc<Mutex<Dj>>, motor: Arc<Mutex<Motor>>, cual: usize) {
    std::thread::spawn(move || {
        let (voz, lista) = {
            let d = dj.lock().unwrap();
            let Some(v) = d.ajustes.voces.get(cual).cloned() else { return };
            let p = d.voces_listas.get(&v.ruta).cloned();
            (v, p)
        };
        let p = match lista {
            Some(p) => p,
            None => match std::panic::catch_unwind(|| Pista::cargar(Path::new(&voz.ruta))).unwrap_or(Err("está dañado".into())) {
                Ok(mut p) => {
                    p.pcm.truncate(p.rate as usize * 20);
                    let p = Arc::new(p);
                    dj.lock().unwrap().voces_listas.insert(voz.ruta, p.clone());
                    p
                }
                Err(e) => return dj.lock().unwrap().avisos.push(format!("No pude abrir «{}»: {e}", voz.nombre)),
            },
        };
        motor.lock().unwrap().efectos.archivo(p);
    });
}

/// Todas las canciones que hay en unas carpetas o archivos, sin repetir rutas.
fn encontrar(rutas: &[PathBuf]) -> Vec<PathBuf> {
    let grabadas = grabar::carpeta();
    let grabadas = grabadas.canonicalize().unwrap_or(grabadas);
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
        // Las noches grabadas no son canciones.
        .filter(|p| !p.starts_with(&grabadas))
        .collect();
    v.into_iter().collect()
}

/// Busca música en carpetas o archivos y la analiza en segundo plano.
pub fn agregar(dj: Arc<Mutex<Dj>>, rutas: Vec<PathBuf>) {
    std::thread::spawn(move || {
        let rutas: Vec<PathBuf> = rutas.into_iter().map(|r| r.canonicalize().unwrap_or(r)).collect();
        {
            let mut d = dj.lock().unwrap();
            d.ajustes.quitadas.retain(|q| !rutas.iter().any(|r| Path::new(q).starts_with(r)));
            for r in rutas.iter().filter(|r| r.is_dir()) {
                let dentro = d.ajustes.carpetas.iter().any(|c| r.starts_with(c));
                if !dentro {
                    d.ajustes.carpetas.retain(|c| !Path::new(c).starts_with(r));
                    d.ajustes.carpetas.push(r.to_string_lossy().into_owned());
                }
            }
            d.guardar_ajustes = true;
        }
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
            d.ajustes.loca.vistas = encontrar(std::slice::from_ref(&carpeta)).iter().map(|p| texto(p)).collect();
            d.ajustes.quitadas.retain(|q| !Path::new(q).starts_with(&carpeta));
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

fn texto(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Lo que se recuerda entre una revisión de carpetas y la siguiente.
#[derive(Default)]
struct Vigia {
    /// Archivo nuevo → tamaño que tenía. Se espera a que deje de crecer: puede estarse copiando.
    creciendo: HashMap<PathBuf, u64>,
    /// Huella de los archivos que no están en la biblioteca, para no leerlos en cada vuelta.
    huellas: HashMap<(PathBuf, u64), u64>,
    /// Canciones perdidas que ya se buscaron sin éxito (un disco desconectado).
    sin_rastro: HashSet<String>,
    /// Archivos que no se pudieron analizar: no se insiste mientras no cambien.
    fallidos: HashMap<PathBuf, u64>,
}

/// Está pendiente de las carpetas mientras la app esté abierta: canciones nuevas, movidas o borradas.
pub fn vigilar(dj: Arc<Mutex<Dj>>) {
    std::thread::spawn(move || {
        let mut v = Vigia::default();
        loop {
            // Si está analizando, se espera: así no se analiza dos veces lo mismo.
            if dj.lock().unwrap().progreso.total == 0 {
                revisar(&dj, &mut v);
            }
            std::thread::sleep(Duration::from_secs(6));
        }
    });
}

fn revisar(dj: &Mutex<Dj>, v: &mut Vigia) {
    let (biblioteca, ajustes) = {
        let d = dj.lock().unwrap();
        (d.biblioteca.clone(), d.ajustes.clone())
    };
    let loca = ajustes.loca.carpeta.as_ref().map(PathBuf::from);
    let conocidas: HashSet<&str> = biblioteca.iter().map(|c| c.ruta.as_str()).collect();
    let perdidas: Vec<&Arc<Cancion>> = biblioteca.iter().filter(|c| !Path::new(&c.ruta).exists()).collect();

    let raices: Vec<PathBuf> = ajustes.carpetas.iter().map(PathBuf::from).chain(loca.clone()).collect();
    let halladas = encontrar(&raices);
    let mut candidatas: std::collections::BTreeSet<PathBuf> = halladas.iter().cloned().collect();
    let buscar = perdidas.iter().any(|c| !v.sin_rastro.contains(&c.ruta));
    if buscar {
        // Una canción movida suele estar cerca, o en otra de las carpetas donde ya hay música.
        let vecinas: HashSet<&Path> = biblioteca.iter().filter_map(|c| Path::new(&c.ruta).parent()).collect();
        let cerca: HashSet<&Path> = perdidas.iter().filter_map(|c| Path::new(&c.ruta).parent()?.parent()).collect();
        for p in cerca {
            let v = walkdir::WalkDir::new(p).max_depth(3).into_iter().flatten().map(|e| e.into_path());
            candidatas.extend(encontrar(&v.filter(|p| p.is_file()).collect::<Vec<_>>()));
        }
        for p in vecinas {
            let dentro = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path());
            candidatas.extend(encontrar(&dentro.filter(|p| p.is_file()).collect::<Vec<_>>()));
        }
    }
    let tamano = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let mut creciendo = HashMap::new();
    let nuevas: Vec<PathBuf> = candidatas
        .into_iter()
        .filter(|p| !conocidas.contains(texto(p).as_str()))
        .filter(|p| {
            let t = tamano(p);
            creciendo.insert(p.clone(), t);
            v.creciendo.get(p) == Some(&t)
        })
        .collect();
    // ¿Todo lo que hay por mirar está quieto? Si no, todavía no se da nada por borrado.
    let quieto = nuevas.len() == creciendo.len();
    v.creciendo = creciendo;

    // 1. Las que ya no están donde estaban: se movieron o se borraron.
    let mut movidas: Vec<(String, Option<String>)> = vec![];
    v.sin_rastro.retain(|r| perdidas.iter().any(|c| c.ruta == *r));
    if !perdidas.is_empty() {
        let mut por_huella: HashMap<u64, String> = HashMap::new();
        for p in &nuevas {
            let h = *v.huellas.entry((p.clone(), tamano(p))).or_insert_with(|| analisis::huella(p));
            por_huella.insert(h, texto(p));
        }
        // También puede estar ya en la biblioteca con su ruta nueva.
        for c in biblioteca.iter().filter(|c| Path::new(&c.ruta).exists()) {
            por_huella.insert(c.huella, c.ruta.clone());
        }
        por_huella.remove(&0);
        for c in perdidas {
            let p = Path::new(&c.ruta);
            if let Some(n) = por_huella.get(&c.huella) {
                movidas.push((c.ruta.clone(), Some(n.clone())));
            } else if p.parent().is_some_and(|d| d.exists()) && quieto && buscar {
                movidas.push((c.ruta.clone(), None));
            } else if quieto && buscar {
                // Si no está ni la carpeta, puede ser un disco desconectado: se conserva.
                v.sin_rastro.insert(c.ruta.clone());
            }
        }
    }
    if !movidas.is_empty() {
        let mut d = dj.lock().unwrap();
        for (vieja, nueva) in movidas {
            d.mudar(&vieja, nueva.as_deref());
        }
    }

    dj.lock().unwrap().extra.malas.retain(|r, _| Path::new(r).exists());

    // 2. Archivos nuevos dentro de las carpetas que la persona agregó.
    let conocidas: HashSet<String> = dj.lock().unwrap().biblioteca.iter().map(|c| c.ruta.clone()).collect();
    let por_traer: Vec<PathBuf> = nuevas
        .into_iter()
        .filter(|p| raices.iter().any(|r| p.starts_with(r)))
        .filter(|p| !conocidas.contains(&texto(p)) && !ajustes.quitadas.contains(&texto(p)))
        .filter(|p| v.fallidos.get(p) != Some(&tamano(p)))
        .collect();
    if !por_traer.is_empty() {
        incorporar(dj, &por_traer, |_, _| {});
        // Los que no entraron son copias o están dañados.
        let d = dj.lock().unwrap();
        for p in por_traer {
            if d.buscar(&texto(&p)).is_none() {
                v.fallidos.insert(p.clone(), tamano(&p));
            }
        }
    }

    // 3. Lo que haya llegado a la carpeta de la hora loca entra a su lista.
    let Some(loca) = loca.filter(|l| l.exists()) else { return };
    let dentro: Vec<PathBuf> = halladas.into_iter().filter(|p| p.starts_with(&loca)).collect();
    let por_ver: Vec<String> = dentro.iter().map(|p| texto(p)).filter(|p| !ajustes.loca.vistas.contains(p)).collect();
    let hay: HashSet<String> = dentro.iter().map(|p| texto(p)).collect();
    if por_ver.is_empty() && hay.len() == ajustes.loca.vistas.len() {
        return;
    }
    let cuales: Vec<(String, u64)> = por_ver.into_iter().map(|r| (r.clone(), analisis::huella(Path::new(&r)))).collect();
    let mut d = dj.lock().unwrap();
    if d.ajustes.loca.carpeta != ajustes.loca.carpeta {
        return; // La cambiaron mientras se revisaba.
    }
    for (r, h) in cuales {
        let c = d.buscar(&r).or_else(|| d.biblioteca.iter().find(|c| h != 0 && c.huella == h)).map(|c| c.ruta.clone());
        // Si no está en la biblioteca todavía (se está copiando), se mira en la próxima vuelta.
        if let Some(c) = c {
            d.poner_de_carpeta(&c);
            d.ajustes.loca.vistas.insert(r);
        }
    }
    d.ajustes.loca.vistas.retain(|r| hay.contains(r));
    d.guardar_ajustes = true;
}

/// Completa el género de las canciones que se analizaron antes de que Rumbix lo leyera.
pub fn completar_generos(dj: Arc<Mutex<Dj>>) {
    std::thread::spawn(move || {
        let faltan: Vec<String> = {
            let d = dj.lock().unwrap();
            d.biblioteca.iter().filter(|c| c.genero.is_none()).map(|c| c.ruta.clone()).collect()
        };
        for grupo in faltan.chunks(50) {
            let v: HashMap<&String, String> = grupo
                .iter()
                .filter(|r| Path::new(r).exists())
                .map(|r| {
                    let e = std::panic::catch_unwind(|| crate::audio::etiquetas(Path::new(r)));
                    (r, e.ok().and_then(|e| e.genero).unwrap_or_default())
                })
                .collect();
            let mut d = dj.lock().unwrap();
            for c in &mut d.biblioteca {
                if let Some(g) = v.get(&c.ruta) {
                    Arc::make_mut(c).genero = Some(g.clone());
                }
            }
            d.guardar_biblioteca = true;
            d.revision += 1;
        }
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
                        Ok(mut c) => {
                            let ruta = c.ruta.clone();
                            d.extra.malas.remove(&ruta);
                            // Si la persona había corregido el ritmo al doble o a la mitad, se respeta.
                            if let Some(v) = d.buscar(&ruta).filter(|v| v.a.bpm > 0.0 && v.modificado == c.modificado) {
                                let veces = v.a.bpm / c.a.bpm;
                                if [0.5, 2.0].iter().any(|k| (veces / k - 1.0).abs() < 0.03) {
                                    c.a.bpm = v.a.bpm;
                                }
                            }
                            d.biblioteca.retain(|x| x.ruta != ruta);
                            d.biblioteca.push(Arc::new(c));
                            d.guardar_biblioteca = true;
                            d.revision += 1;
                            cada(&mut d, &ruta);
                        }
                        Err(e) => {
                            d.extra.malas.insert(p.to_string_lossy().into_owned(), e);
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
            noche: Noche::default(),
            extra: Extra::default(),
            guardar_noche: false,
            voces_listas: HashMap::new(),
            fila: vec![],
            saltadas: HashSet::new(),
            pronostico: Default::default(),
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
    fn la_noche_se_cumple_en_el_orden_que_la_persona_la_deja() {
        let (dj, m, r) = fiesta(
            "noche",
            &[("a", 120.0, 5.0), ("b", 121.0, 5.0), ("c", 122.0, 5.0), ("d", 123.0, 5.0), ("lejos", 170.0, 5.0)],
        );
        let mut t = Local::now();
        dj.lock().unwrap().elegir(&r[0], true);
        avanzar(&dj, &m, &mut t, 5);
        {
            let mut d = dj.lock().unwrap();
            assert_eq!(d.que_viene(6), [1, 2, 3, 4].map(|i| r[i].clone()), "sin tocar nada, por parecido");
            d.poner_fila(vec![r[4].clone(), r[3].clone(), r[0].clone()]);
            assert_eq!(d.que_viene(3), [4, 3, 2].map(|i| r[i].clone()), "primero lo que puso la persona");
            d.quitar_de_fila(&r[3]);
            d.quitar_de_fila(&r[1]);
            assert_eq!(d.que_viene(4), [4, 2, 3].map(|i| r[i].clone()), "la que no quiso no vuelve");
            d.poner_fila(vec![r[4].clone(), r[3].clone()]);
        }
        let orden = avanzar(&dj, &m, &mut t, 190);
        assert_eq!(orden[..4], [0, 4, 3, 2].map(|i| r[i].clone()));
        assert_eq!(dj.lock().unwrap().sonaron_antes(2).last(), Some(&r[3]));
    }

    #[test]
    fn los_pedidos_se_ponen_en_la_cola_y_suenan_en_ese_orden() {
        let (dj, m, r) = fiesta(
            "cola",
            &[("a", 120.0, 5.0), ("b", 121.0, 5.0), ("c", 122.0, 5.0), ("d", 123.0, 5.0), ("e", 124.0, 5.0), ("f", 125.0, 5.0)],
        );
        let mut t = Local::now();
        dj.lock().unwrap().elegir(&r[0], true);
        avanzar(&dj, &m, &mut t, 5);
        {
            let mut d = dj.lock().unwrap();
            let sigue = d.siguiente.clone().unwrap().0;
            assert_eq!(sigue, r[1]);
            let ids: Vec<u32> = [5, 3, 4].iter().map(|&i| d.pedir(&r[i], "", "x").unwrap()).collect();
            d.aceptar_en(ids[0], false);
            d.aceptar_en(ids[1], false);
            assert_eq!(d.cola(), [r[5].clone(), r[3].clone()]);
            assert_eq!(d.que_viene(3), [r[1].clone(), r[5].clone(), r[3].clone()], "la que ya iba a seguir no se mueve");
            d.aceptar_en(ids[2], true);
            assert_eq!(d.que_viene(3), [r[4].clone(), r[5].clone(), r[3].clone()]);
            d.a_la_cola(r[5].clone());
            assert_eq!(d.cola(), [r[4].clone(), r[3].clone(), r[5].clone()], "si ya estaba, pasa al final");
        }
        let orden = avanzar(&dj, &m, &mut t, 260);
        let v: Vec<_> = orden.iter().filter(|x| [&r[4], &r[3], &r[5]].contains(x)).cloned().collect();
        assert_eq!(v, [r[4].clone(), r[3].clone(), r[5].clone()]);
    }

    #[test]
    fn un_pedido_entra_donde_mejor_pega_y_se_cumple() {
        use crate::fiesta::Suerte;
        let (dj, m, r) = fiesta(
            "pedido",
            &[("a", 120.0, 5.0), ("b", 121.0, 5.0), ("c", 122.0, 5.0), ("d", 123.0, 5.0), ("pedida", 123.0, 5.0)],
        );
        let mut t = Local::now();
        dj.lock().unwrap().elegir(&r[0], true);
        avanzar(&dj, &m, &mut t, 5);
        let id = {
            let mut d = dj.lock().unwrap();
            d.saltadas.insert(r[4].clone());
            let id = d.pedir(&r[4], "Marta", "x").unwrap();
            assert_eq!(d.pedir(&r[4], "Luis", "y").unwrap(), id, "la misma canción suma, no se repite");
            assert_eq!(d.extra.pedidos[0].votos.len(), 2);
            d.pedir(&r[2], "", "x").unwrap();
            d.pedir(&r[3], "", "x").unwrap();
            assert!(d.pedir(&r[0], "", "x").is_err(), "máximo tres por persona");
            d.rechazar_pedido(2);
            d.aceptar_pedido(id);
            let v = d.que_viene(5);
            assert_eq!(v[0], r[1], "la que sigue no se mueve");
            assert!(v.contains(&r[4]), "{v:?}");
            id
        };
        let orden = avanzar(&dj, &m, &mut t, 230);
        assert!(orden.contains(&r[4]));
        let d = dj.lock().unwrap();
        assert_eq!(d.extra.pedidos.iter().find(|p| p.id == id).unwrap().suerte, Suerte::Sono);
        assert_eq!(d.extra.pedidos.iter().find(|p| p.id == 2).unwrap().suerte, Suerte::No);
    }

    #[test]
    fn la_comida_es_suave_y_despues_sube_de_a_poquitos() {
        let (dj, m, r) = fiesta("comida", &[("a", 120.0, 3.0), ("dura", 120.0, 9.0), ("suave", 90.0, 2.0), ("media", 121.0, 4.5)]);
        let mut t = Local::now();
        let mut d = dj.lock().unwrap();
        d.cambiar_rumbo(Rumbo::Comida);
        d.elegir(&r[0], true);
        drop(d);
        avanzar(&dj, &m, &mut t, 5);
        assert_eq!(dj.lock().unwrap().sugerencias[0].ruta, r[2]);
        assert!(m.lock().unwrap().fondo < 0.6);
        dj.lock().unwrap().cambiar_rumbo(Rumbo::Mantener);
        avanzar(&dj, &m, &mut t, 1);
        let f = m.lock().unwrap().fondo;
        assert!(f < 0.7, "el volumen no salta: {f}");
        assert_eq!(dj.lock().unwrap().rumbo(), Rumbo::Subir);
        assert_eq!(dj.lock().unwrap().sugerencias[0].ruta, r[3], "primero la media, no la dura");
    }

    #[test]
    fn un_perfil_arma_la_fiesta_y_limita_la_musica() {
        let (dj, _, r) = fiesta("perfil", &[("a", 120.0, 5.0), ("b", 121.0, 5.0)]);
        let mut d = dj.into_inner().unwrap();
        let carpeta = Path::new(&r[0]).parent().unwrap().to_string_lossy().into_owned();
        d.ajustes.musica = vec![carpeta];
        d.ajustes.loca.lista = vec![r[1].clone()];
        d.ajustes.mezcla = 7.0;
        d.guardar_perfil("  Grado de Ana ");
        d.usar_perfil("Matrimonio");
        assert_eq!((d.ajustes.rumbo, d.ajustes.loca.programada, d.ajustes.musica.len()), (Rumbo::Comida, true, 0));
        assert_eq!(d.ajustes.loca.lista.len(), 1, "los de fábrica no borran la lista");
        d.ajustes.loca.lista.clear();
        d.usar_perfil("Grado de Ana");
        assert_eq!((d.ajustes.mezcla, d.ajustes.loca.lista.len()), (7.0, 1));
        assert!(d.es_de_hoy(&r[0]) && !d.es_de_hoy("/otra/x.mp3"));
        d.borrar_perfil("Grado de Ana");
        assert_eq!(d.ajustes.perfiles.len(), 2);
    }

    #[test]
    fn la_fiesta_se_acaba_a_la_hora_con_la_cancion_escogida() {
        let datos: Vec<(String, f32, f32)> = (0..12).map(|i| (format!("s{i}"), 120.0 + i as f32 * 0.3, 5.0)).collect();
        let datos: Vec<(&str, f32, f32)> = datos.iter().map(|d| (d.0.as_str(), d.1, d.2)).collect();
        let (dj, m, r) = fiesta("cierre", &datos);
        let mut t = Local::now();
        dj.lock().unwrap().elegir(&r[0], true);
        avanzar(&dj, &m, &mut t, 3);
        {
            let mut d = dj.lock().unwrap();
            d.ajustes.ultima = Some(r[11].clone());
            d.poner_cierre(Some(t.timestamp() + 260));
            assert_eq!(d.rumbo(), Rumbo::Calmar, "ya va bajando");
            assert_eq!(d.que_viene(8).last(), Some(&r[11]));
        }
        let t0 = t;
        let mut orden = vec![];
        while !dj.lock().unwrap().extra.cerrada && (t - t0).num_seconds() < 600 {
            orden.extend(avanzar(&dj, &m, &mut t, 5));
        }
        orden.dedup();
        assert_eq!(orden.last(), Some(&r[11]));
        let tarde = (t - t0).num_seconds() - 260;
        assert!(tarde.abs() < 50, "se pasó {tarde} segundos");
        // En silencio hasta que la persona quiera seguir.
        avanzar(&dj, &m, &mut t, 20);
        assert!(!m.lock().unwrap().suena());
        dj.lock().unwrap().alternar(&m, false);
        avanzar(&dj, &m, &mut t, 5);
        assert!(m.lock().unwrap().suena());
    }

    #[test]
    fn la_noche_se_retoma_donde_iba() {
        let (dj, m, r) = fiesta("retoma", &[("a", 120.0, 5.0), ("b", 121.0, 5.0), ("c", 122.0, 5.0)]);
        let mut t = Local::now();
        dj.lock().unwrap().elegir(&r[0], true);
        avanzar(&dj, &m, &mut t, 20);
        dj.lock().unwrap().poner_fila(vec![r[2].clone()]);
        dj.lock().unwrap().pedir(&r[1], "Ana", "x").unwrap();
        let foto = dj.lock().unwrap().foto().unwrap();
        let foto: Retomar = serde_json::from_str(&serde_json::to_string(&foto).unwrap()).unwrap();
        // Se fue la luz.
        let (dj, m, r2) = fiesta("retoma", &[("a", 120.0, 5.0), ("b", 121.0, 5.0), ("c", 122.0, 5.0)]);
        assert_eq!(r, r2);
        dj.lock().unwrap().extra.retomar = Some(foto);
        dj.lock().unwrap().retomar_noche(t);
        avanzar(&dj, &m, &mut t, 1);
        let seg = m.lock().unwrap().decks[0].segundos();
        assert!((17.0..21.0).contains(&seg), "{seg}");
        let mut d = dj.lock().unwrap();
        assert_eq!(d.que_viene(1), [r[2].clone()]);
        assert_eq!(d.extra.pedidos.len(), 1);
    }

    #[test]
    fn no_repite_hasta_que_suene_todo() {
        let (dj, m, r) = fiesta("repite", &[("a", 120.0, 5.0), ("copia", 120.0, 5.0), ("c", 124.0, 5.0), ("d", 126.0, 5.0)]);
        {
            let mut d = dj.lock().unwrap();
            for i in [0, 1] {
                let c = Arc::make_mut(&mut d.biblioteca[i]);
                (c.titulo, c.artista) = ("Misma".into(), "Alguien".into());
            }
            d.elegir(&r[0], true);
        }
        let mut t = Local::now();
        avanzar(&dj, &m, &mut t, 5);
        let sug = |dj: &Mutex<Dj>| -> Vec<String> { dj.lock().unwrap().sugerencias.iter().map(|s| s.ruta.clone()).collect() };
        // La copia cuenta como ya sonada.
        assert_eq!(sug(&dj), [r[2].clone(), r[3].clone()]);
        dj.lock().unwrap().olvidar_sonadas(None);
        assert_eq!(sug(&dj).len(), 2);
        assert_eq!(avanzar(&dj, &m, &mut t, 1), [r[0].clone()], "olvidar no cambia lo que suena");
        // Ocho horas después ya es otra fiesta.
        let c = dj.lock().unwrap().biblioteca[3].clone();
        dj.lock().unwrap().marcar_sonada(&c, t + TimeDelta::hours(9));
        assert_eq!(dj.lock().unwrap().noche.sonaron.len(), 1);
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
        let mut v = Vigia::default();
        revisar(&dj, &mut v);
        assert_eq!(dj.lock().unwrap().biblioteca.len(), 3, "espera a que termine de copiarse");
        revisar(&dj, &mut v);
        assert_eq!(dj.lock().unwrap().biblioteca.len(), 4);
        assert!(dj.lock().unwrap().ajustes.loca.lista[1].ends_with("cuatro.wav"));

        // Se mueve una de la carpeta grande a la de la hora loca: cambia de sitio y entra a la lista.
        dj.lock().unwrap().votar(&texto(&fiesta_dir.join("uno.wav").canonicalize().unwrap()), true);
        std::fs::rename(fiesta_dir.join("uno.wav"), loca.join("uno.wav")).unwrap();
        revisar(&dj, &mut v);
        revisar(&dj, &mut v);
        {
            let d = dj.lock().unwrap();
            assert_eq!((d.biblioteca.len(), d.ajustes.loca.lista.len()), (4, 3), "no queda duplicada");
            let uno = d.ajustes.loca.lista.iter().find(|r| r.ends_with("Hora Loca/uno.wav")).expect("entra a la lista");
            assert_eq!(d.votos(uno).prende, 1, "conserva sus votos");
        }
        // De vuelta: sale de la lista, sigue en la biblioteca.
        std::fs::rename(loca.join("uno.wav"), fiesta_dir.join("uno.wav")).unwrap();
        revisar(&dj, &mut v);
        revisar(&dj, &mut v);
        {
            let d = dj.lock().unwrap();
            assert_eq!((d.biblioteca.len(), d.ajustes.loca.lista.len()), (4, 2));
        }
        // Borrada del disco: sale de todo. Quitada a mano: no vuelve sola.
        std::fs::remove_file(fiesta_dir.join("uno.wav")).unwrap();
        let dos = texto(&fiesta_dir.join("dos.wav").canonicalize().unwrap());
        dj.lock().unwrap().quitar(&dos);
        revisar(&dj, &mut v);
        revisar(&dj, &mut v);
        let quedan: Vec<String> = dj.lock().unwrap().biblioteca.iter().map(|c| c.ruta.clone()).collect();
        assert!(!quedan.iter().any(|r| r.ends_with("uno.wav") || *r == dos), "{quedan:?}");
        // Se desconecta el disco: no se pierde nada.
        let n = quedan.len();
        std::fs::rename(&fiesta_dir, base.join("otra")).unwrap();
        std::fs::rename(base.join("otra"), base.with_extension("fuera")).unwrap();
        revisar(&dj, &mut v);
        revisar(&dj, &mut v);
        assert_eq!(dj.lock().unwrap().biblioteca.len(), n);
        std::fs::remove_dir_all(base.with_extension("fuera")).unwrap();
        let mut d = dj.lock().unwrap();
        d.quitar_carpeta_loca();
        assert!(d.ajustes.loca.lista.is_empty());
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
