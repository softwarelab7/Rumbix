//! La ventana.

use std::sync::{Arc, Mutex};

use chrono::Local;
use eframe::egui::{
    self, Align, Align2, Button, CentralPanel, Color32, ComboBox, CornerRadius, DragValue, FontId,
    Frame, Key, Layout, Margin, Panel, Pos2, Rect, RichText, ScrollArea, Sense, Slider, Stroke,
    StrokeKind, TextEdit, Ui, Vec2, pos2, vec2,
};

use mezclador::analisis::{Cancion, Tonalidad};
use mezclador::dj::{self, Dj};
use mezclador::motor::{Cita, Motor};
use mezclador::sugerir::{self, Rumbo};

const FONDO: Color32 = Color32::from_rgb(20, 17, 15);
const PANEL: Color32 = Color32::from_rgb(31, 27, 24);
const ALTO: Color32 = Color32::from_rgb(45, 39, 35);
const TEXTO: Color32 = Color32::from_rgb(244, 236, 226);
const TENUE: Color32 = Color32::from_rgb(168, 156, 144);
const DECK_A: Color32 = Color32::from_rgb(255, 176, 32);
const DECK_B: Color32 = Color32::from_rgb(62, 201, 188);
const FRIO: Color32 = Color32::from_rgb(120, 180, 255);
const LOCA: Color32 = Color32::from_rgb(255, 74, 138);
const ALTO_DECK: f32 = 206.0;
const COLORES: [Color32; 2] = [DECK_A, DECK_B];

#[derive(Clone, Copy, PartialEq)]
enum Orden {
    Titulo,
    Bpm,
    Tono,
    Energia,
}

pub struct Ventana {
    dj: Arc<Mutex<Dj>>,
    motor: Arc<Mutex<Motor>>,
    busqueda: String,
    orden: Orden,
    al_reves: bool,
}

/// Lo que la ventana necesita saber de cada deck, copiado rápido para no frenar el audio.
struct Foto {
    cancion: Option<Arc<Cancion>>,
    seg: f64,
    sonando: bool,
    velocidad: f64,
}

impl Ventana {
    pub fn nueva(cc: &eframe::CreationContext<'_>, dj: Arc<Mutex<Dj>>, motor: Arc<Mutex<Motor>>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| {
            let v = &mut s.visuals;
            v.panel_fill = FONDO;
            v.window_fill = PANEL;
            v.extreme_bg_color = ALTO;
            v.override_text_color = Some(TEXTO);
            v.selection.bg_fill = DECK_A.gamma_multiply(0.35);
            v.selection.stroke = Stroke::new(1.0, DECK_A);
            v.slider_trailing_fill = true;
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::same(5);
                w.weak_bg_fill = ALTO;
                w.bg_fill = ALTO;
            }
            // Las casillas y los controles deslizantes usan bg_fill: más claro para que se noten.
            v.widgets.inactive.bg_fill = Color32::from_rgb(78, 69, 62);
            v.widgets.hovered.weak_bg_fill = Color32::from_rgb(64, 56, 50);
            v.widgets.hovered.bg_stroke = Stroke::NONE;
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
        });
        Self { dj, motor, busqueda: String::new(), orden: Orden::Titulo, al_reves: false }
    }
}

impl eframe::App for Ventana {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));

        let soltados: Vec<_> =
            ui.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !soltados.is_empty() {
            dj::agregar(self.dj.clone(), soltados);
        }

        let dj = self.dj.clone();
        let mut d = dj.lock().unwrap();
        let (fotos, activo, cruce, mezclando, pausado, nivel, cita) = {
            let m = self.motor.lock().unwrap();
            let foto = |i: usize| {
                let k = &m.decks[i];
                Foto { cancion: k.cancion.clone(), seg: k.segundos(), sonando: k.sonando, velocidad: k.velocidad }
            };
            ([foto(0), foto(1)], m.activo, m.cruce(), m.en_transicion(), m.pausado, m.nivel, m.falta_cita().zip(m.cita))
        };

        let escribiendo = ui.ctx().memory(|m| m.focused().is_some());
        if !escribiendo && ui.input(|i| i.key_pressed(Key::Space)) {
            self.pausar(&mut d, pausado);
        }
        // A quién se le anota la reacción: a la que más se oye en este momento.
        let se_oye = fotos[(cruce > 0.5) as usize]
            .cancion
            .as_ref()
            .filter(|_| d.sonando.is_some())
            .map(|c| c.ruta.clone());
        if !escribiendo && let Some(r) = &se_oye {
            for (tecla, prendio) in [(Key::P, true), (Key::E, false)] {
                if ui.input(|i| i.key_pressed(tecla)) {
                    d.votar(r, prendio);
                }
            }
        }

        let marco = |c: Color32| Frame::new().fill(c).inner_margin(Margin::symmetric(16, 10));
        Panel::top("barra").frame(marco(PANEL)).show_separator_line(false).show(ui, |ui| {
            self.barra(ui, &mut d);
        });
        Panel::top("decks").frame(marco(FONDO)).show_separator_line(false).show(ui, |ui| {
            let ancho = (ui.available_width() - 200.0) / 2.0 - 12.0;
            ui.horizontal(|ui| {
                self.deck(ui, 0, &fotos[0], activo, ancho, cita.map(|c| c.1.en));
                ui.allocate_ui_with_layout(vec2(200.0, ALTO_DECK), Layout::top_down(Align::Center), |ui| {
                    self.centro(ui, &mut d, cruce, mezclando, pausado, nivel, cita, se_oye);
                });
                self.deck(ui, 1, &fotos[1], activo, ancho, cita.map(|c| c.1.en));
            });
        });
        Panel::right("lado")
            .frame(marco(PANEL))
            .resizable(false)
            .exact_size(400.0)
            .show_separator_line(false)
            .show(ui, |ui| {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    // Espacio para que la barra de desplazamiento no tape los botones.
                    ui.set_max_width(ui.available_width() - 10.0);
                    self.sugerencias(ui, &mut d);
                    ui.add_space(18.0);
                    self.hora_loca(ui, &mut d);
                });
            });
        CentralPanel::default().frame(marco(FONDO)).show(ui, |ui| self.biblioteca(ui, &mut d));
    }
}

impl Ventana {
    fn pausar(&self, d: &mut Dj, pausado: bool) {
        d.alternar(&self.motor, pausado);
    }

    fn barra(&mut self, ui: &mut Ui, d: &mut Dj) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Mezclador").size(20.0).strong());
            ui.add_space(12.0);
            if ui.button("Agregar carpeta").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                dj::agregar(self.dj.clone(), vec![p]);
            }
            if ui.button("Agregar canciones").clicked()
                && let Some(v) =
                    rfd::FileDialog::new().add_filter("Música", mezclador::audio::EXTENSIONES).pick_files()
            {
                dj::agregar(self.dj.clone(), v);
            }
            if d.progreso.total > 0 {
                ui.spinner();
                ui.label(format!("Analizando {} de {}", d.progreso.hechas + 1, d.progreso.total));
            } else if let Some(a) = d.avisos.last().cloned() {
                let extra = if d.avisos.len() > 1 { format!("  (+{})", d.avisos.len() - 1) } else { String::new() };
                let todos = d.avisos.join("\n");
                let ancho = (ui.available_width() - 330.0).max(80.0);
                ui.scope(|ui| {
                    ui.set_max_width(ancho);
                    ui.add(egui::Label::new(RichText::new(format!("{a}{extra}")).color(DECK_A)).truncate())
                        .on_hover_text(todos);
                });
                if ui.small_button("Listo").clicked() {
                    d.avisos.clear();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(Local::now().format("%H:%M").to_string()).size(18.0).monospace());
                ui.add_space(10.0);
                if let Some(l) = &d.loca {
                    let m = (l.fin - Local::now()).num_minutes() + 1;
                    ui.label(RichText::new(format!("HORA LOCA · quedan {m} min")).color(LOCA).strong());
                } else if let Some(t) = d.proxima_loca {
                    let s = (t - Local::now()).num_seconds().max(0);
                    let falta = if s >= 3600 {
                        format!("{} h {} min", s / 3600, s % 3600 / 60)
                    } else {
                        format!("{}:{:02}", s / 60, s % 60)
                    };
                    ui.label(RichText::new(format!("Hora loca en {falta}")).color(LOCA));
                }
            });
        });
    }

    fn deck(&mut self, ui: &mut Ui, i: usize, f: &Foto, activo: usize, ancho: f32, cita: Option<f64>) {
        let color = COLORES[i];
        let (r, _) = ui.allocate_exact_size(vec2(ancho, ALTO_DECK), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, 8, PANEL);
        if f.sonando && i == activo {
            p.rect_stroke(r, 8, Stroke::new(1.5, color), StrokeKind::Inside);
        }
        let r = r.shrink(14.0);
        p.text(r.left_top(), Align2::LEFT_TOP, ["A", "B"][i], FontId::proportional(22.0), color);
        let Some(c) = &f.cancion else {
            p.text(r.center(), Align2::CENTER_CENTER, "Deck libre", FontId::proportional(15.0), TENUE);
            return;
        };
        let x = r.left() + 30.0;
        let max = r.width() - 30.0 - 130.0;
        texto(ui, pos2(x, r.top()), &c.titulo, 17.0, TEXTO, max);
        texto(ui, pos2(x, r.top() + 22.0), &c.artista, 13.0, TENUE, max);
        p.text(
            r.right_top(),
            Align2::RIGHT_TOP,
            format!("{:.1}", c.a.bpm as f64 * f.velocidad),
            FontId::monospace(24.0),
            color,
        );
        let cambio = (f.velocidad - 1.0) * 100.0;
        let nota = if cambio.abs() < 0.05 { "BPM".to_string() } else { format!("BPM ({cambio:+.1} %)") };
        p.text(r.right_top() + vec2(0.0, 27.0), Align2::RIGHT_TOP, nota, FontId::proportional(12.0), TENUE);

        // Onda: clic para saltar.
        let onda = Rect::from_min_max(pos2(r.left(), r.top() + 50.0), pos2(r.right(), r.bottom() - 36.0));
        let resp = ui.interact(onda, ui.scope_id().with(("onda", i)), Sense::click());
        let avance = (f.seg.max(0.0) / c.duracion as f64) as f32;
        let n = (onda.width() / 3.0) as usize;
        for k in 0..n {
            let a = k * c.a.onda.len() / n;
            let b = ((k + 1) * c.a.onda.len() / n).max(a + 1).min(c.a.onda.len());
            let alto = c.a.onda[a..b].iter().copied().max().unwrap_or(0) as f32 / 255.0;
            let h = (alto * onda.height()).max(2.0);
            let paso = k as f32 / n as f32 <= avance;
            let col = if paso { color } else { Color32::from_rgb(92, 82, 74) };
            let cx = onda.left() + k as f32 * 3.0;
            p.rect_filled(Rect::from_center_size(pos2(cx + 1.0, onda.center().y), vec2(2.0, h)), 0, col);
        }
        // Rayitas donde empieza cada frase; más altas donde la canción cambia más.
        let en_x = |t: f64| onda.left() + (t / c.duracion as f64) as f32 * onda.width();
        for fr in &c.a.frases {
            let (x, y) = (en_x(fr.t as f64), onda.bottom() + 11.0);
            p.line_segment([pos2(x, y), pos2(x, y - 3.0 - 6.0 * fr.fuerza)], Stroke::new(1.5, TENUE));
        }
        if let Some(en) = cita.filter(|_| i == activo) {
            let x = en_x(en);
            p.line_segment([pos2(x, onda.top()), pos2(x, onda.bottom() + 11.0)], Stroke::new(2.0, COLORES[1 - i]));
        }
        let px = onda.left() + avance * onda.width();
        p.line_segment([pos2(px, onda.top()), pos2(px, onda.bottom())], Stroke::new(1.5, TEXTO));
        if resp.clicked()
            && let Some(q) = resp.interact_pointer_pos()
        {
            let t = ((q.x - onda.left()) / onda.width()) as f64 * c.duracion as f64;
            self.motor.lock().unwrap().saltar(i, t);
        }

        ficha_tono(&p, pos2(r.left(), r.bottom() - 18.0), c.a.tonalidad);
        p.text(
            pos2(r.left() + 48.0, r.bottom()),
            Align2::LEFT_BOTTOM,
            c.a.tonalidad.nombre(),
            FontId::proportional(13.0),
            TENUE,
        );
        let falta = (c.duracion as f64 - f.seg).max(0.0);
        let estado = if f.sonando { format!("-{}", reloj(falta as f32)) } else { "en espera".into() };
        p.text(r.right_bottom(), Align2::RIGHT_BOTTOM, estado, FontId::monospace(14.0), TEXTO);
    }

    #[allow(clippy::too_many_arguments)]
    fn centro(
        &mut self,
        ui: &mut Ui,
        d: &mut Dj,
        cruce: f32,
        mezclando: bool,
        pausado: bool,
        nivel: f32,
        cita: Option<(f64, Cita)>,
        se_oye: Option<String>,
    ) {
        ui.add_space(6.0);
        let sin_iniciar = d.sonando.is_none();
        let txt = if sin_iniciar { "Empezar" } else if pausado { "Seguir" } else { "Pausar" };
        let b = Button::new(RichText::new(txt).size(16.0).color(FONDO).strong()).fill(TEXTO);
        if ui.add_enabled(!d.biblioteca.is_empty(), b.min_size(vec2(170.0, 36.0))).clicked() {
            self.pausar(d, pausado);
        }
        let pedida = cita.filter(|c| c.1.pedida && d.mezclar_ya);
        let puede = !sin_iniciar && !mezclando && !pausado && (!d.mezclar_ya || pedida.is_some());
        let txt = match pedida {
            _ if mezclando => "Mezclando…".to_string(),
            Some((falta, _)) => format!("Entra en {:.0} s", falta.ceil()),
            None => "Mezclar ya".to_string(),
        };
        let ayuda = "Espera el comienzo de la próxima frase. Toca otra vez para que entre de inmediato.";
        if ui.add_enabled(puede, Button::new(txt).min_size(vec2(170.0, 30.0))).on_hover_text(ayuda).clicked() {
            d.sin_esperar = d.mezclar_ya;
            d.mezclar_ya = true;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_space(9.0);
            let mio = d.voto.as_ref().filter(|v| Some(&v.0) == se_oye.as_ref()).map(|v| v.1);
            for (t, prendio, color, ayuda) in [
                ("Prendió", true, LOCA, "La gente se prendió con esta canción (tecla P)"),
                ("Enfrió", false, FRIO, "La pista se enfrió con esta canción (tecla E)"),
            ] {
                let marcado = mio == Some(prendio);
                let t = RichText::new(t).color(if marcado { FONDO } else { color });
                let b = Button::new(t).fill(if marcado { color } else { ALTO }).min_size(vec2(82.0, 30.0));
                if ui.add_enabled(se_oye.is_some(), b).on_hover_text(ayuda).clicked()
                    && let Some(r) = &se_oye
                {
                    d.votar(r, prendio);
                }
            }
        });

        ui.add_space(4.0);
        let (r, _) = ui.allocate_exact_size(vec2(170.0, 20.0), Sense::hover());
        let p = ui.painter();
        p.text(r.left_center(), Align2::LEFT_CENTER, "A", FontId::proportional(13.0), DECK_A);
        p.text(r.right_center(), Align2::RIGHT_CENTER, "B", FontId::proportional(13.0), DECK_B);
        let via = r.shrink2(vec2(18.0, 8.0));
        p.rect_filled(via, 2, ALTO);
        let x = via.left() + via.width() * cruce;
        p.rect_filled(Rect::from_center_size(pos2(x, via.center().y), vec2(10.0, 18.0)), 3, TEXTO);

        let (r, _) = ui.allocate_exact_size(vec2(170.0, 5.0), Sense::hover());
        ui.painter().rect_filled(r, 2, ALTO);
        let lleno = Rect::from_min_size(r.min, vec2(r.width() * nivel.min(1.0), r.height()));
        ui.painter().rect_filled(lleno, 2, if nivel > 0.95 { LOCA } else { DECK_B });

        ui.horizontal(|ui| {
            ui.add_space(15.0);
            ui.label(RichText::new("Volumen").size(12.0).color(TENUE));
            ui.spacing_mut().slider_width = 100.0;
            if ui.add(Slider::new(&mut d.ajustes.volumen, 0.0..=1.0).show_value(false)).changed() {
                d.guardar_ajustes = true;
            }
        });
    }

    fn sugerencias(&mut self, ui: &mut Ui, d: &mut Dj) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Qué sigue").size(17.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .checkbox(&mut d.ajustes.automatico, "Mezclar sola")
                    .on_hover_text("Al acabar cada canción, entra sola la elegida o la mejor sugerencia.")
                    .changed()
                {
                    d.guardar_ajustes = true;
                }
            });
        });
        if d.loca.is_none() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Energía").color(TENUE));
                for (r, t) in [(Rumbo::Calmar, "Calmar"), (Rumbo::Mantener, "Mantener"), (Rumbo::Subir, "Subir")] {
                    if ui.selectable_value(&mut d.ajustes.rumbo, r, t).changed() {
                        d.guardar_ajustes = true;
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Cada mezcla dura").color(TENUE));
            ui.spacing_mut().slider_width = 130.0;
            if ui.add(Slider::new(&mut d.ajustes.mezcla, 3.0..=20.0).step_by(1.0).fixed_decimals(0).suffix(" s")).changed() {
                d.guardar_ajustes = true;
            }
        });
        ui.add_space(4.0);

        // Si lo que sigue no está entre las tres (elegida a mano o de la lista loca), va primero.
        let mut filas: Vec<(Arc<Cancion>, f32, String)> = d
            .sugerencias
            .iter()
            .filter_map(|s| Some((d.buscar(&s.ruta)?.clone(), s.puntos, s.motivo.clone())))
            .collect();
        if let Some((r, _)) = &d.siguiente
            && !filas.iter().any(|f| f.0.ruta == *r)
            && let Some(c) = d.buscar(r)
        {
            let (p, m) = match &d.sonando {
                Some(a) => sugerir::puntuar_con_pista(a, c, d.rumbo(), d.votos(r)),
                None => (0.0, "para empezar".into()),
            };
            filas.insert(0, (c.clone(), p, m));
        }
        if filas.is_empty() {
            let t = if d.biblioteca.is_empty() {
                "Agrega una carpeta con música. Cuando algo esté sonando, aquí verás las tres que mejor combinan."
            } else if d.sonando.is_none() {
                "Dale Empezar o elige una canción de la lista."
            } else {
                "Agrega más canciones para tener qué sugerir."
            };
            ui.label(RichText::new(t).color(TENUE));
        }
        for (c, puntos, motivo) in filas {
            let elegida = d.siguiente.as_ref().is_some_and(|s| s.0 == c.ruta);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
            let p = ui.painter().clone();
            let color = if d.loca.is_some() { LOCA } else { DECK_A };
            p.rect_filled(r, 6, if resp.hovered() || elegida { ALTO } else { FONDO });
            if elegida {
                p.rect_stroke(r, 6, Stroke::new(1.5, color), StrokeKind::Inside);
            }
            let q = r.shrink2(vec2(12.0, 8.0));
            p.text(q.left_center(), Align2::LEFT_CENTER, format!("{:.0}", puntos.min(100.0)), FontId::monospace(22.0), color);
            let x = q.left() + 48.0;
            let w = q.width() - 48.0 - 96.0;
            texto(ui, pos2(x, q.top()), &rotulo(&c), 14.0, TEXTO, w);
            let m = if elegida { format!("Sigue · {motivo}") } else { motivo };
            texto(ui, pos2(x, q.top() + 24.0), &m, 12.0, TENUE, q.width() - 48.0);
            p.text(pos2(q.right() - 44.0, q.top()), Align2::RIGHT_TOP, format!("{:.0}", c.a.bpm), FontId::monospace(14.0), TEXTO);
            ficha_tono(&p, pos2(q.right() - 38.0, q.top()), c.a.tonalidad);
            if resp.on_hover_text("Clic para que sea la siguiente").clicked() {
                d.elegir(&c.ruta, false);
            }
        }
    }

    fn hora_loca(&mut self, ui: &mut Ui, d: &mut Dj) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Hora loca").size(17.0).strong().color(LOCA));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if d.loca.is_some() {
                    if ui.button("Terminar").clicked() {
                        d.terminar_loca();
                    }
                } else {
                    let b = Button::new(RichText::new("¡Arrancar ya!").color(FONDO).strong()).fill(LOCA);
                    if ui.add_enabled(!d.biblioteca.is_empty(), b).clicked() {
                        d.iniciar_loca(Local::now());
                        self.motor.lock().unwrap().pausado = false;
                    }
                }
            });
        });

        let mut cambio = false;
        ui.horizontal(|ui| {
            cambio |= ui.checkbox(&mut d.ajustes.loca.programada, "Empieza sola a las").changed();
            let l = &mut d.ajustes.loca;
            let (mut h12, mut pm) = ((l.hora + 11) % 12 + 1, l.hora >= 12);
            let mut mover = ui.add(DragValue::new(&mut h12).range(1..=12)).changed();
            ui.label(":");
            mover |= ui
                .add(DragValue::new(&mut l.minuto).range(0..=59).custom_formatter(|n, _| format!("{n:02.0}")))
                .changed();
            ComboBox::from_id_salt("ampm").width(62.0).selected_text(if pm { "p. m." } else { "a. m." }).show_ui(
                ui,
                |ui| {
                    mover |= ui.selectable_value(&mut pm, false, "a. m.").changed();
                    mover |= ui.selectable_value(&mut pm, true, "p. m.").changed();
                },
            );
            if mover {
                l.hora = h12 % 12 + if pm { 12 } else { 0 };
                cambio = true;
            }
        });
        if cambio {
            d.reprogramar();
        }
        ui.horizontal(|ui| {
            let l = &mut d.ajustes.loca;
            let mut c = false;
            ui.label(RichText::new("Dura").color(TENUE));
            c |= ui.add(DragValue::new(&mut l.dura_min).range(5..=240).suffix(" min")).changed();
            ui.label(RichText::new("Por canción").color(TENUE));
            c |= ui
                .add(DragValue::new(&mut l.corte).range(0..=300).speed(1.0).custom_formatter(|n, _| {
                    if n == 0.0 { "completa".into() } else { format!("{n:.0} s") }
                }))
                .on_hover_text("Con un corte corto entra directo a la parte más movida. En 0 suena completa.")
                .changed();
            d.guardar_ajustes |= c;
        });
        ui.add_space(4.0);

        let lista: Vec<(String, Option<Arc<Cancion>>)> =
            d.ajustes.loca.lista.iter().map(|r| (r.clone(), d.buscar(r).cloned())).collect();
        let prendidas = d.mas_prendidas(15);
        if !prendidas.is_empty()
            && ui
                .button("Agregar las que más prenden")
                .on_hover_text("Hasta 15 canciones que marcaste con «Prendió».")
                .clicked()
        {
            d.ajustes.loca.lista.extend(prendidas);
            d.guardar_ajustes = true;
        }
        if lista.is_empty() {
            ui.label(
                RichText::new("Arma la lista con el botón «+ Loca» de cada canción. Si la dejas vacía, pone las más movidas y las que más han prendido.")
                    .color(TENUE),
            );
            return;
        }
        ui.horizontal(|ui| {
            let s = if lista.len() == 1 { "" } else { "es" };
            ui.label(RichText::new(format!("{} canción{s}", lista.len()).replace("ónes", "ones")).color(TENUE));
            if ui.small_button("Ordenar para que peguen").clicked() {
                let v = lista.iter().filter_map(|(_, c)| c.as_deref()).collect();
                d.ajustes.loca.lista = sugerir::ordenar(v);
                d.guardar_ajustes = true;
            }
        });
        for (i, (ruta, c)) in lista.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:>2}", i + 1)).monospace().color(TENUE));
                let t = c.as_ref().map_or("(ya no está en la biblioteca)".into(), |c| rotulo(c));
                let ancho = ui.available_width() - 150.0;
                let (r, _) = ui.allocate_exact_size(vec2(ancho, 22.0), Sense::hover());
                texto(ui, r.left_top() + vec2(0.0, 2.0), &t, 13.0, TEXTO, ancho);
                ui.label(
                    RichText::new(c.as_ref().map_or(String::new(), |c| format!("{:>3.0}", c.a.bpm)))
                        .monospace()
                        .color(TENUE),
                );
                let v = &mut d.ajustes.loca.lista;
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.spacing_mut().button_padding = vec2(6.0, 2.0);
                if flecha(ui, i > 0, true).on_hover_text("Subir").clicked() {
                    v.swap(i, i - 1);
                    d.guardar_ajustes = true;
                } else if flecha(ui, i + 1 < v.len(), false).on_hover_text("Bajar").clicked() {
                    v.swap(i, i + 1);
                    d.guardar_ajustes = true;
                } else if ui.button("×").on_hover_text("Quitar").clicked() {
                    v.retain(|r| r != ruta);
                    d.guardar_ajustes = true;
                }
            });
        }
    }

    fn biblioteca(&mut self, ui: &mut Ui, d: &mut Dj) {
        if d.biblioteca.is_empty() {
            ui.centered_and_justified(|ui| {
                let t = if d.progreso.total > 0 {
                    "Analizando tu música. Las canciones van apareciendo aquí."
                } else {
                    "Arrastra aquí tu carpeta de música, o usa «Agregar carpeta»."
                };
                ui.label(RichText::new(t).size(16.0).color(TENUE));
            });
            return;
        }
        ui.horizontal(|ui| {
            let n = d.biblioteca.len();
            ui.label(RichText::new("Tu música").size(17.0).strong());
            ui.label(RichText::new(format!("{n}")).color(TENUE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(TextEdit::singleline(&mut self.busqueda).hint_text("Buscar").desired_width(200.0));
            });
        });

        // Columnas, medidas desde la derecha.
        let ancho = ui.available_width() - 12.0;
        let (c_bot, c_dur, c_ene, c_tono, c_bpm) =
            (ancho - 150.0, ancho - 205.0, ancho - 275.0, ancho - 330.0, ancho - 385.0);
        let (cab, _) = ui.allocate_exact_size(vec2(ancho, 22.0), Sense::hover());
        for (x, w, t, o) in [
            (10.0, 120.0, "Canción", Orden::Titulo),
            (c_bpm, 50.0, "BPM", Orden::Bpm),
            (c_tono, 48.0, "Tono", Orden::Tono),
            (c_ene, 62.0, "Energía", Orden::Energia),
        ] {
            let r = Rect::from_min_size(cab.min + vec2(x, 0.0), vec2(w, 22.0));
            let resp = ui.interact(r, ui.scope_id().with(t), Sense::click());
            if resp.clicked() {
                self.al_reves = self.orden == o && !self.al_reves;
                self.orden = o;
            }
            let color = if self.orden == o || resp.hovered() { TEXTO } else { TENUE };
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, t, FontId::proportional(12.0), color);
        }

        let b = sin_tildes(&self.busqueda);
        let mut v: Vec<Arc<Cancion>> = d
            .biblioteca
            .iter()
            .filter(|c| b.is_empty() || sin_tildes(&format!("{} {}", c.artista, c.titulo)).contains(&b))
            .cloned()
            .collect();
        match self.orden {
            Orden::Titulo => v.sort_by_cached_key(|c| sin_tildes(&c.titulo)),
            Orden::Bpm => v.sort_by(|a, b| a.a.bpm.total_cmp(&b.a.bpm)),
            Orden::Tono => v.sort_by_key(|c| (c.a.tonalidad.numero(), !c.a.tonalidad.menor)),
            Orden::Energia => v.sort_by(|a, b| b.a.energia.total_cmp(&a.a.energia)),
        }
        if self.al_reves {
            v.reverse();
        }
        if v.is_empty() {
            ui.label(RichText::new("Ninguna canción coincide con la búsqueda.").color(TENUE));
            return;
        }

        ui.spacing_mut().item_spacing.y = 2.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, 42.0, v.len(), |ui, filas| {
            for c in &v[filas] {
                let (r, resp) = ui.allocate_exact_size(vec2(ancho, 42.0), Sense::click());
                let suena = d.sonando.as_ref().is_some_and(|s| s.ruta == c.ruta);
                let sono = d.ya_sonaron.contains(&c.ruta) && !suena;
                let encima = ui.rect_contains_pointer(r);
                let p = ui.painter().clone();
                if suena || encima {
                    p.rect_filled(r, 5, if suena { ALTO } else { PANEL });
                }
                let col = if sono { TENUE } else { TEXTO };
                let w = c_bpm - 24.0;
                texto(ui, r.min + vec2(10.0, 4.0), &c.titulo, 14.0, if suena { DECK_A } else { col }, w);
                let votos = d.votos(&c.ruta);
                let mut partes = vec![];
                if !c.artista.is_empty() {
                    partes.push(c.artista.clone());
                }
                if votos.prende > 0 {
                    partes.push(format!("prendió {}", votos.prende));
                }
                if votos.enfria > 0 {
                    partes.push(format!("enfrió {}", votos.enfria));
                }
                if sono {
                    partes.push("ya sonó".into());
                }
                let sub = partes.join(" · ");
                texto(ui, r.min + vec2(10.0, 23.0), &sub, 12.0, TENUE, w);
                let cy = r.center().y;
                let en = |x: f32| pos2(r.left() + x, cy);
                p.text(en(c_bpm), Align2::LEFT_CENTER, format!("{:.0}", c.a.bpm), FontId::monospace(14.0), col);
                ficha_tono(&p, en(c_tono) - vec2(0.0, 9.0), c.a.tonalidad);
                for k in 0..10 {
                    let h = 4.0 + k as f32 * 1.4;
                    let lleno = (k as f32) < c.a.energia.round();
                    let q = Rect::from_min_max(
                        pos2(r.left() + c_ene + k as f32 * 5.0, cy + 9.0 - h),
                        pos2(r.left() + c_ene + k as f32 * 5.0 + 3.0, cy + 9.0),
                    );
                    p.rect_filled(q, 0, if lleno { DECK_B } else { ALTO });
                }
                p.text(en(c_dur), Align2::LEFT_CENTER, reloj(c.duracion), FontId::monospace(13.0), TENUE);

                let caja = Rect::from_min_max(pos2(r.left() + c_bot, r.top() + 7.0), pos2(r.right() - 6.0, r.bottom() - 7.0));
                let (a, b) = caja.split_left_right_at_x(caja.left() + 76.0);
                let b = b.with_min_x(b.left() + 5.0);
                if ui.put(a, Button::new(RichText::new("Siguiente").size(12.0))).clicked() {
                    d.elegir(&c.ruta, false);
                }
                let ya = d.ajustes.loca.lista.contains(&c.ruta);
                let t = RichText::new(if ya { "En loca" } else { "+ Loca" }).size(12.0);
                let boton = if ya { Button::new(t.color(FONDO)).fill(LOCA) } else { Button::new(t.color(LOCA)) };
                if ui.put(b, boton).clicked() {
                    if ya {
                        d.ajustes.loca.lista.retain(|x| *x != c.ruta);
                    } else {
                        d.ajustes.loca.lista.push(c.ruta.clone());
                    }
                    d.guardar_ajustes = true;
                }
                if resp.double_clicked() {
                    d.elegir(&c.ruta, true);
                }
                resp.context_menu(|ui| {
                    if ui.button("Poner ya").clicked() {
                        d.elegir(&c.ruta, true);
                        ui.close();
                    }
                    for (t, por) in [("El ritmo real es el doble", 2.0), ("El ritmo real es la mitad", 0.5)] {
                        let queda = c.a.bpm * por;
                        if (40.0..=240.0).contains(&queda)
                            && ui.button(format!("{t} ({queda:.0} BPM)")).clicked()
                        {
                            d.corregir_bpm(&c.ruta, por);
                            ui.close();
                        }
                    }
                    if ui.button("Quitar de la biblioteca").clicked() {
                        d.quitar(&c.ruta);
                        ui.close();
                    }
                });
            }
        });
    }
}

fn rotulo(c: &Cancion) -> String {
    if c.artista.is_empty() { c.titulo.clone() } else { format!("{} · {}", c.titulo, c.artista) }
}

fn reloj(s: f32) -> String {
    format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
}

fn sin_tildes(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            _ => c,
        })
        .collect()
}

/// Texto de una línea que termina en "…" si no cabe.
fn texto(ui: &Ui, en: Pos2, t: &str, tam: f32, color: Color32, ancho: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(t.into(), FontId::proportional(tam), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(ancho.max(20.0));
    let g = ui.painter().layout_job(job);
    ui.painter().galley(en, g, color);
}

/// Ficha con el código Camelot. Colores parecidos = tonalidades que combinan.
fn ficha_tono(p: &egui::Painter, en: Pos2, t: Tonalidad) {
    let tono = (t.numero() - 1) as f32 / 12.0;
    let color = egui::ecolor::Hsva::new(tono, if t.menor { 0.6 } else { 0.4 }, 0.92, 1.0);
    let r = Rect::from_min_size(en, Vec2::new(38.0, 18.0));
    p.rect_filled(r, 4, color);
    p.text(r.center(), Align2::CENTER_CENTER, t.camelot(), FontId::monospace(12.0), FONDO);
}

/// Botón con un triángulo dibujado: la fuente no trae flechas.
fn flecha(ui: &mut Ui, activa: bool, arriba: bool) -> egui::Response {
    let resp = ui.add_enabled(activa, Button::new("").min_size(vec2(20.0, 20.0)));
    let (c, h) = (resp.rect.center(), if arriba { -3.0 } else { 3.0 });
    let color = if activa { TEXTO } else { TENUE.gamma_multiply(0.4) };
    ui.painter().add(egui::Shape::convex_polygon(
        vec![c + vec2(-4.0, -h), c + vec2(4.0, -h), c + vec2(0.0, h)],
        color,
        Stroke::NONE,
    ));
    resp
}
