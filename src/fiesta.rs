//! Lo que acompaña a la fiesta: pedidos de los invitados, perfiles, modo comida y archivos malos.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::analisis::Cancion;
use crate::dj::Dj;
use crate::sugerir::{self, Rumbo};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Suerte {
    Espera,
    Aceptada,
    Sono,
    No,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pedido {
    pub id: u32,
    pub ruta: String,
    pub quien: String,
    /// Aparatos que la pidieron. Entre más, más arriba.
    pub votos: Vec<String>,
    pub suerte: Suerte,
}

/// Cuántos pedidos puede tener esperando cada invitado, y cuántos en total.
const POR_INVITADO: usize = 3;
const EN_TOTAL: usize = 60;

/// Un tipo de fiesta con todo armado.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Perfil {
    pub nombre: String,
    pub rumbo: Rumbo,
    pub mezcla: f32,
    pub programada: bool,
    pub hora: u32,
    pub minuto: u32,
    pub dura: u32,
    pub corte: u32,
    pub anima: bool,
    /// `None`: deja la lista de la hora loca como esté.
    pub lista: Option<Vec<String>>,
    pub carpeta: Option<String>,
    pub de_carpeta: Vec<String>,
    /// Solo música de estas carpetas. Vacío: toda.
    pub musica: Vec<String>,
}

impl Default for Perfil {
    fn default() -> Self {
        Self {
            nombre: String::new(),
            rumbo: Rumbo::Mantener,
            mezcla: 10.0,
            programada: false,
            hora: 0,
            minuto: 0,
            dura: 60,
            corte: 90,
            anima: true,
            lista: None,
            carpeta: None,
            de_carpeta: vec![],
            musica: vec![],
        }
    }
}

pub fn perfiles_de_fabrica() -> Vec<Perfil> {
    vec![
        Perfil { nombre: "Matrimonio".into(), rumbo: Rumbo::Comida, mezcla: 12.0, programada: true, ..Default::default() },
        Perfil { nombre: "Rumba con amigos".into(), rumbo: Rumbo::Subir, mezcla: 8.0, dura: 45, ..Default::default() },
    ]
}

/// Dónde iba la noche, por si se va la luz o se cierra la app.
#[derive(Clone, Serialize, Deserialize)]
pub struct Retomar {
    pub sonando: String,
    pub seg: f64,
    pub fila: Vec<String>,
    /// Hora loca en marcha: cuándo termina y qué le falta.
    pub loca: Option<(i64, Vec<String>)>,
    pub pedidos: Vec<Pedido>,
    pub cuando: i64,
}

/// En los últimos 40 minutos la energía va bajando.
const BAJADA: f64 = 2400.0;

#[derive(Default)]
pub struct Extra {
    /// Reloj del DJ, en segundos, y cómo va la que suena: por dónde y cuánto le falta.
    pub ahora: i64,
    pub seg: f64,
    pub resta: f64,
    /// La canción con la que se acaba la fiesta, cuando ya se decidió.
    pub ultima_puesta: Option<String>,
    /// Ya sonó la última: no se pone nada más hasta que la persona quiera.
    pub cerrada: bool,
    pub retomar: Option<Retomar>,
    /// Al retomar, la canción entra por donde iba.
    pub desde: Option<(String, f64)>,
    pub guardado: i64,
    pub pedidos: Vec<Pedido>,
    ultimo: u32,
    /// Archivos que no se pudieron analizar, con el motivo.
    pub malas: HashMap<String, String>,
    /// Canciones que faltan para terminar de subir la energía después de la comida.
    pub subiendo: u8,
    /// Volumen que aplica el modo comida: baja y sube despacio.
    pub fondo: Option<f32>,
}

impl Dj {
    pub fn cambiar_rumbo(&mut self, r: Rumbo) {
        // De la comida a la rumba se pasa de a poquitos, no de un golpe.
        self.extra.subiendo = if self.ajustes.rumbo == Rumbo::Comida && r != Rumbo::Comida && r != Rumbo::Calmar { 5 } else { 0 };
        self.ajustes.rumbo = r;
        self.guardar_ajustes = true;
        self.recalcular();
    }

    /// Volumen del modo comida, moviéndose despacio. Se llama en cada paso del DJ.
    pub fn volumen_de_fondo(&mut self) -> f32 {
        let meta = if self.ajustes.rumbo == Rumbo::Comida && self.loca.is_none() { 0.55 } else { 1.0 };
        let v = self.extra.fondo.unwrap_or(meta);
        let v = if (v - meta).abs() < 0.004 { meta } else { v + (meta - v).signum() * 0.003 };
        self.extra.fondo = Some(v);
        v
    }

    /// La música de esta fiesta: solo las carpetas del perfil, si las tiene.
    pub fn es_de_hoy(&self, ruta: &str) -> bool {
        self.ajustes.musica.is_empty() || self.ajustes.musica.iter().any(|m| Path::new(ruta).starts_with(m))
    }

    // ---------- El cierre ----------

    /// Segundos que faltan para la hora de acabar.
    pub fn falta_cierre(&self) -> Option<f64> {
        self.ajustes.cierre.map(|c| (c - self.extra.ahora) as f64)
    }

    pub fn va_bajando(&self) -> bool {
        self.falta_cierre().is_some_and(|f| f < BAJADA)
    }

    /// Hora a la que se acaba. `None`: sin hora.
    pub fn poner_cierre(&mut self, hora: Option<i64>) {
        self.ajustes.cierre = hora;
        self.extra.ultima_puesta = None;
        self.extra.cerrada = false;
        self.guardar_ajustes = true;
        if self.siguiente.as_ref().is_some_and(|s| !s.1) {
            self.siguiente = None;
        }
        self.recalcular();
        self.decidir();
    }

    /// Lo que dura sonando una canción antes de que entre la otra.
    pub fn aporta(&self, ruta: &str) -> f64 {
        let corte = match (&self.loca, self.ajustes.loca.corte) {
            (Some(_), c) if c > 0 => c as f64,
            _ => f64::MAX,
        };
        self.buscar(ruta).map_or(200.0, |c| (c.duracion as f64 - self.ajustes.mezcla as f64).max(10.0).min(corte))
    }

    /// ¿Lo que sigue debe ser lo último? `quedan`: segundos entre el final de la que suena y la hora.
    pub(crate) fn toca_cerrar(&self, quedan: f64, candidata: &str) -> bool {
        let c = self.ajustes.ultima.as_deref().unwrap_or(candidata);
        quedan < 1.6 * self.buscar(c).map_or(200.0, |c| c.duracion as f64)
    }

    // ---------- Retomar ----------

    pub(crate) fn foto(&self) -> Option<Retomar> {
        let c = self.sonando.as_ref()?;
        let mano = self.siguiente.iter().filter(|s| s.1).map(|s| s.0.clone());
        Some(Retomar {
            sonando: c.ruta.clone(),
            seg: self.extra.seg,
            fila: mano.chain(self.fila.iter().cloned()).collect(),
            loca: self.loca.as_ref().map(|l| (l.fin.timestamp(), l.faltan.iter().cloned().collect())),
            pedidos: self.extra.pedidos.iter().filter(|p| p.suerte == Suerte::Espera).cloned().collect(),
            cuando: self.extra.ahora,
        })
    }

    pub fn no_retomar(&mut self) {
        self.extra.retomar = None;
        let _ = std::fs::remove_file(crate::dj::carpeta_datos().join("retomar.json"));
    }

    /// Sigue la noche donde quedó: la misma canción, en el mismo punto, y lo que ya estaba armado.
    pub fn retomar_noche(&mut self, ahora: chrono::DateTime<chrono::Local>) {
        let Some(r) = self.extra.retomar.take() else { return };
        if self.sonando.is_some() || self.buscar(&r.sonando).is_none() {
            return;
        }
        self.extra.ultimo = r.pedidos.iter().map(|p| p.id).max().unwrap_or(0).max(self.extra.ultimo);
        self.extra.pedidos = r.pedidos;
        self.fila = r.fila.into_iter().filter(|x| *x != r.sonando).collect();
        if let Some((fin, faltan)) = r.loca
            && fin > ahora.timestamp() + 60
        {
            let fin = ahora + chrono::TimeDelta::seconds(fin - ahora.timestamp());
            self.loca = Some(crate::dj::LocaActiva { fin, faltan: faltan.into() });
        }
        // Un par de segundos antes, para que se reconozca.
        self.extra.desde = Some((r.sonando.clone(), (r.seg - 2.0).max(0.0)));
        self.elegir(&r.sonando, true);
    }

    // ---------- Pedidos ----------

    /// Un invitado (o la persona) pide una canción. `aparato` identifica el teléfono.
    pub fn pedir(&mut self, ruta: &str, quien: &str, aparato: &str) -> Result<u32, String> {
        if self.buscar(ruta).is_none() {
            return Err("Esa canción ya no está.".into());
        }
        let en_espera = |p: &&mut Pedido| p.suerte == Suerte::Espera;
        if let Some(p) = self.extra.pedidos.iter_mut().filter(en_espera).find(|p| p.ruta == ruta) {
            if !p.votos.iter().any(|v| v == aparato) {
                p.votos.push(aparato.to_string());
            }
            return Ok(p.id);
        }
        if self.que_viene(8).iter().take(1 + self.fila.len()).any(|r| r == ruta) {
            return Err("Esa ya viene en camino.".into());
        }
        let esperan = self.extra.pedidos.iter().filter(|p| p.suerte == Suerte::Espera);
        let (mut suyos, mut todos) = (0, 0);
        for p in esperan {
            todos += 1;
            suyos += (p.votos.first().is_some_and(|v| v == aparato)) as usize;
        }
        if aparato != "dj" && suyos >= POR_INVITADO {
            return Err(format!("Ya tienes {POR_INVITADO} pedidos esperando. Dale chance al DJ."));
        }
        if todos >= EN_TOTAL {
            return Err("El DJ tiene muchos pedidos. Intenta en un rato.".into());
        }
        self.extra.ultimo += 1;
        self.extra.pedidos.push(Pedido {
            id: self.extra.ultimo,
            ruta: ruta.to_string(),
            quien: quien.chars().filter(|c| !c.is_control()).take(24).collect::<String>().trim().to_string(),
            votos: vec![aparato.to_string()],
            suerte: Suerte::Espera,
        });
        Ok(self.extra.ultimo)
    }

    /// La mete en la noche, en el puesto de los próximos donde mejor pega con las de los lados.
    pub fn aceptar_pedido(&mut self, id: u32) {
        let Some(p) = self.extra.pedidos.iter_mut().find(|p| p.id == id && p.suerte == Suerte::Espera) else { return };
        p.suerte = Suerte::Aceptada;
        let ruta = p.ruta.clone();
        if self.sonando.is_none() {
            return self.fila.push(ruta);
        }
        let mut viene = self.que_viene(6);
        viene.retain(|r| *r != ruta);
        let puesto = self.mejor_puesto(&ruta, &viene);
        let fijas = self.fila.clone();
        let mano = self.siguiente.as_ref().filter(|s| s.1).map(|s| s.0.clone());
        let mut v: Vec<String> = viene[..puesto].to_vec();
        v.push(ruta);
        v.extend(viene[puesto..].iter().filter(|r| fijas.contains(r) || mano.as_ref() == Some(r)).cloned());
        self.poner_fila(v);
    }

    /// La acepta donde diga la persona: de siguiente, o al final de la cola.
    pub fn aceptar_en(&mut self, id: u32, siguiente: bool) {
        let Some(p) = self.extra.pedidos.iter_mut().find(|p| p.id == id && p.suerte == Suerte::Espera) else { return };
        p.suerte = Suerte::Aceptada;
        let ruta = p.ruta.clone();
        if siguiente {
            self.de_siguiente(ruta);
        } else {
            self.a_la_cola(ruta);
        }
    }

    /// La pone de primera y conserva el orden de lo que ya estaba en la cola.
    pub fn de_siguiente(&mut self, ruta: String) {
        let v = std::iter::once(ruta).chain(self.cola()).collect();
        self.poner_fila(v);
    }

    /// La pone de última en la cola. La cola va antes de lo que escogería Rumbix;
    /// solo espera si la que sigue ya está lista para entrar.
    pub fn a_la_cola(&mut self, ruta: String) {
        if self.sonando.as_ref().is_some_and(|c| c.ruta == ruta) {
            return;
        }
        self.rotas.remove(&ruta);
        self.saltadas.remove(&ruta);
        if let Some(s) = self.siguiente.as_mut().filter(|s| s.0 == ruta) {
            s.1 = true;
        } else if let Some(l) = &mut self.loca {
            l.faltan.retain(|r| *r != ruta);
            l.faltan.push_back(ruta);
        } else {
            self.fila.retain(|r| *r != ruta);
            self.fila.push(ruta);
        }
    }

    /// Lo que la persona ha puesto en la cola, en orden.
    pub fn cola(&self) -> Vec<String> {
        self.siguiente.iter().filter(|s| s.1).map(|s| s.0.clone()).chain(self.fila.clone()).collect()
    }

    fn mejor_puesto(&self, ruta: &str, viene: &[String]) -> usize {
        let (Some(x), Some(actual)) = (self.buscar(ruta), &self.sonando) else { return 0 };
        let c = |r: &String| self.buscar(r).map(|c| c.as_ref());
        let pega = |a: &Cancion, b: &Cancion| sugerir::puntuar(a, b, Rumbo::Mantener).0;
        // La que sigue ya puede estar lista para entrar: se mete de la segunda en adelante, si hay.
        let desde = viene.len().min(1);
        (desde..=viene.len().min(5))
            .max_by(|&a, &b| {
                let p = |i: usize| {
                    let antes = if i == 0 { Some(actual.as_ref()) } else { c(&viene[i - 1]) };
                    let despues = viene.get(i).and_then(c);
                    let mut n = 0.0;
                    let mut v = 0.0;
                    for (x, y) in [(antes, Some(x.as_ref())), (Some(x.as_ref()), despues)] {
                        if let (Some(x), Some(y)) = (x, y) {
                            v += pega(x, y);
                            n += 1.0;
                        }
                    }
                    // Cada puesto de espera pesa un poquito: quien pide quiere oírla pronto.
                    v / f32::max(n, 1.0) - 3.0 * i as f32
                };
                p(a).total_cmp(&p(b)).then(b.cmp(&a))
            })
            .unwrap_or(0)
    }

    pub fn rechazar_pedido(&mut self, id: u32) {
        if let Some(p) = self.extra.pedidos.iter_mut().find(|p| p.id == id && p.suerte == Suerte::Espera) {
            p.suerte = Suerte::No;
        }
    }

    /// Una canción acaba de entrar: si alguien la pidió, su pedido se cumplió.
    pub(crate) fn cumplir_pedido(&mut self, ruta: &str) {
        for p in self.extra.pedidos.iter_mut().filter(|p| p.ruta == ruta && p.suerte != Suerte::No) {
            p.suerte = Suerte::Sono;
        }
        // Se guardan los últimos para que cada quien vea qué pasó con el suyo.
        let n = self.extra.pedidos.len();
        if n > 300 {
            self.extra.pedidos.drain(..n - 300);
        }
    }

    // ---------- Perfiles ----------

    pub fn guardar_perfil(&mut self, nombre: &str) {
        let nombre: String = nombre.trim().chars().take(30).collect();
        if nombre.is_empty() {
            return;
        }
        let a = &self.ajustes;
        let p = Perfil {
            nombre: nombre.clone(),
            rumbo: a.rumbo,
            mezcla: a.mezcla,
            programada: a.loca.programada,
            hora: a.loca.hora,
            minuto: a.loca.minuto,
            dura: a.loca.dura_min,
            corte: a.loca.corte,
            anima: a.loca.anima,
            lista: Some(a.loca.lista.clone()),
            carpeta: a.loca.carpeta.clone(),
            de_carpeta: a.loca.de_carpeta.clone(),
            musica: a.musica.clone(),
        };
        match self.ajustes.perfiles.iter_mut().find(|x| x.nombre == nombre) {
            Some(x) => *x = p,
            None => self.ajustes.perfiles.push(p),
        }
        self.ajustes.perfil = nombre;
        self.guardar_ajustes = true;
    }

    /// Arma la fiesta como la dejó guardada el perfil. No toca lo que está sonando.
    pub fn usar_perfil(&mut self, nombre: &str) {
        let Some(p) = self.ajustes.perfiles.iter().find(|p| p.nombre == nombre).cloned() else { return };
        self.ajustes.mezcla = p.mezcla;
        self.ajustes.musica = p.musica;
        self.ajustes.perfil = p.nombre;
        let l = &mut self.ajustes.loca;
        (l.programada, l.hora, l.minuto, l.dura_min, l.corte, l.anima) = (p.programada, p.hora, p.minuto, p.dura, p.corte, p.anima);
        if let Some(v) = p.lista {
            l.lista = v;
            l.de_carpeta = p.de_carpeta;
            if l.carpeta != p.carpeta {
                l.carpeta = p.carpeta;
                l.vistas.clear();
            }
        }
        self.reprogramar();
        self.cambiar_rumbo(p.rumbo);
        if self.sonando.is_some() && self.siguiente.as_ref().is_some_and(|s| !s.1) {
            self.siguiente = None;
            self.decidir();
        }
    }

    pub fn borrar_perfil(&mut self, nombre: &str) {
        self.ajustes.perfiles.retain(|p| p.nombre != nombre);
        if self.ajustes.perfil == nombre {
            self.ajustes.perfil.clear();
        }
        self.guardar_ajustes = true;
    }
}
