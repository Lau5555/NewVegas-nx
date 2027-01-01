//! Desconectar y cambiar de mando en plena partida: qué hay conectado en cada lectura, cuándo se perdió el que se
//! estaba usando (pausa y aviso) y cuándo sólo se cambió por otro (se sigue jugando). Sin tocar la consola, para
//! probarlo en la PC; lo usa el hilo del mando.

/// `HidNpadStyleTag_*`: los dos Joy-Con sueltos, y uno solo de cada lado.
const DOS_JOYCON: u32 = 1 << 2;
const UN_JOYCON: u32 = 1 << 3 | 1 << 4;
/// `HidNpadAttribute_*`: el Joy-Con izquierdo y el derecho, conectados.
const IZQUIERDO_Y_DERECHO: u32 = 1 << 2 | 1 << 4;

/// Lo conectado en una lectura.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Conectados {
    /// Los mandos inalámbricos, un bit por jugador (`active_id_mask`).
    pub jugadores: u8,
    /// Los controles de la propia consola: los de la Switch Lite, o los Joy-Con puestos en los rieles.
    pub integrado: bool,
    pub estilos: u32,
    /// Los atributos del inalámbrico, sin mezclar los del integrado.
    pub atributos: u32,
}

impl Conectados {
    /// De dónde sale la entrada; 0 si no hay nada. Los atributos no cuentan: perder un lado no pega botones.
    pub fn origen(&self) -> u32 {
        u32::from(self.jugadores) | u32::from(self.integrado) << 8 | (self.estilos & 0xffff) << 16
    }

    /// Hay un inalámbrico con los dos lados. A los dos Joy-Con, al perder uno, les queda el mismo estilo.
    fn entero(&self) -> bool {
        self.jugadores != 0
            && match self.estilos {
                e if e & DOS_JOYCON != 0 => self.atributos & IZQUIERDO_Y_DERECHO == IZQUIERDO_Y_DERECHO,
                e => e & UN_JOYCON == 0,
            }
    }

    /// Si de `antes` a ahora se perdió un mando sin que apareciera otro. En la Switch Lite el integrado está siempre:
    /// que siga ahí no es un reemplazo. En las otras aparece al poner los Joy-Con en la consola, y eso sí lo es.
    fn perdio(&self, antes: &Self) -> bool {
        if self.integrado && !antes.integrado {
            return false;
        }
        antes.entero() && !self.entero()
            || antes.jugadores != 0 && self.jugadores == 0
            || antes.integrado && !self.integrado && self.jugadores == 0
    }
}

#[derive(Default)]
pub struct Vigia {
    /// Con qué se venía jugando.
    antes: Conectados,
    /// Hace cuánto falta, en ms.
    falta: f64,
    /// Lo que queda de tener apretado +, en ms.
    pausa: f64,
}

impl Vigia {
    /// Lo que se espera a que vuelva o llegue otro: sacar los Joy-Con de la consola los desconecta un momento.
    pub const ESPERA: f64 = 500.0;
    /// Más de un cuadro del juego, para que vea el botón.
    const APRETADO: f64 = 100.0;

    /// Una lectura, `ms` después de la anterior. `vale`: la consola le está dando la entrada al juego (fuera de HOME);
    /// si no, se juzga al volver. Devuelve si hay que avisar: el mando se perdió jugando y se pone la pausa.
    pub fn mirar(&mut self, ahora: Conectados, ms: f64, vale: bool, jugando: bool) -> bool {
        if !vale {
            self.falta = 0.0;
            return false;
        }
        if ahora.perdio(&self.antes) {
            self.falta += ms;
            if self.falta < Self::ESPERA {
                return false;
            }
            if jugando {
                self.pausa = Self::APRETADO;
            }
        }
        self.antes = ahora;
        std::mem::take(&mut self.falta) >= Self::ESPERA && jugando
    }

    /// Pide la pausa por otro motivo: la consola volvió del reposo.
    pub fn pausar(&mut self) {
        self.pausa = Self::APRETADO;
    }

    /// Si en esta lectura, que duró `ms`, el juego tiene que ver + apretado.
    pub fn apretar(&mut self, ms: f64) -> bool {
        let si = self.pausa > 0.0;
        self.pausa -= if si { ms } else { 0.0 };
        si
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const NADA: Conectados = Conectados { jugadores: 0, integrado: false, estilos: 0, atributos: 0 };
    const LITE: Conectados = Conectados { integrado: true, estilos: 2, ..NADA };
    const PRO: Conectados = Conectados { jugadores: 1, estilos: 1, atributos: 1, ..NADA };
    const JOYCON: Conectados = Conectados { jugadores: 1, estilos: 4, atributos: 0b10101, ..NADA };
    const JOYCON_LITE: Conectados = Conectados { integrado: true, estilos: 6, ..JOYCON };

    /// Pasa de uno a otro y deja correr dos segundos: cuántos avisos hubo y cuánto se apretó +.
    fn pasar(pasos: &[(Conectados, u32)], jugando: bool) -> (u32, u32) {
        let (mut v, mut avisos, mut mas) = (Vigia::default(), 0, 0);
        for &(c, lecturas) in pasos {
            for _ in 0..lecturas {
                avisos += u32::from(v.mirar(c, 10.0, true, jugando));
                mas += u32::from(v.apretar(10.0));
            }
        }
        (avisos, mas)
    }

    #[test]
    fn perder_el_mando_pausa_una_vez() {
        let solo_izquierdo = Conectados { atributos: 0b101, ..JOYCON };
        for (de, a) in [
            (PRO, NADA),
            (JOYCON, NADA),
            (LITE, NADA),
            (JOYCON_LITE, LITE),
            (JOYCON, solo_izquierdo),
            (JOYCON_LITE, Conectados { atributos: 0b10001, ..JOYCON_LITE }),
            (JOYCON, Conectados { estilos: 8, atributos: 0b101, ..JOYCON }),
        ] {
            assert_eq!(pasar(&[(de, 5), (a, 200)], true), (1, 10), "{de:?} {a:?}");
            assert_eq!(pasar(&[(de, 5), (a, 200)], false), (0, 0), "{de:?} {a:?}");
        }
        // Perder un lado y después el otro son dos pérdidas; volver no es ninguna.
        assert_eq!(pasar(&[(JOYCON, 5), (solo_izquierdo, 200), (NADA, 200), (JOYCON, 200)], true).0, 2);
    }

    #[test]
    fn cambiar_de_mando_no_pausa() {
        for (de, a) in [(JOYCON, PRO), (PRO, JOYCON), (JOYCON, LITE), (LITE, JOYCON), (LITE, JOYCON_LITE), (NADA, PRO)] {
            assert_eq!(pasar(&[(de, 5), (a, 200)], true), (0, 0), "{de:?} {a:?}");
            assert_eq!(pasar(&[(de, 5), (NADA, 40), (a, 200)], true), (0, 0), "{de:?} {a:?}");
            assert_ne!(de.origen(), a.origen());
        }
        assert_eq!(NADA.origen(), 0);
    }

    #[test]
    fn en_home_no_se_juzga_hasta_volver() {
        let mut v = Vigia::default();
        v.mirar(JOYCON, 10.0, true, true);
        assert!(!v.mirar(NADA, 5000.0, false, true));
        assert!(!v.mirar(PRO, 10.0, true, true) && !v.apretar(10.0));
        assert!(!v.mirar(NADA, 5000.0, false, true));
        assert!(!v.mirar(NADA, 10.0, true, true));
        assert!(v.mirar(NADA, Vigia::ESPERA, true, true) && v.apretar(10.0));
    }
}
