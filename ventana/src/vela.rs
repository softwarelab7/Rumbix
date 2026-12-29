//! Mientras haya música sonando, el computador no se duerme ni se suspende al bajar la tapa.

use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub struct Vela {
    hijos: Vec<Child>,
    prendida: bool,
}

impl Vela {
    pub fn poner(&mut self, si: bool) {
        if si == self.prendida {
            return;
        }
        self.prendida = si;
        self.apagar();
        if !si {
            return;
        }
        // Cada permiso va aparte: si el sistema niega uno, los otros sirven. `cat` espera en una
        // tubería que se cierra con Rumbix, así que nunca queda nada prendido por error.
        let razon = "--why=Hay música sonando";
        for v in [
            vec!["systemd-inhibit", "--what=sleep:idle", "--who=Rumbix", razon, "--mode=block", "cat"],
            vec!["systemd-inhibit", "--what=handle-lid-switch", "--who=Rumbix", razon, "--mode=block", "cat"],
            vec!["gnome-session-inhibit", "--app-id", "rumbix", "--reason", "Hay música sonando", "--inhibit", "suspend:idle", "cat"],
        ] {
            let c = Command::new(v[0]).args(&v[1..]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            self.hijos.extend(c.ok());
        }
    }

    fn apagar(&mut self) {
        for mut h in self.hijos.drain(..) {
            drop(h.stdin.take());
            let _ = h.wait();
        }
    }
}
