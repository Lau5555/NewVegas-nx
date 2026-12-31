use super::*;

const UNO: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn cerca(a: f32, b: f32) -> bool {
    (a - b).abs() < 2e-3
}

fn iguales(a: Mat3, b: Mat3) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(a, b)| cerca(*a, *b))
}

/// La lectura de un mando con esa orientación (del mando al mundo).
fn lectura(al_mundo: Mat3) -> Muestra {
    let direccion = traspuesta(al_mundo);
    Muestra {
        direccion,
        aceleracion: aplicar_a(direccion, [0.0, 0.0, -1.0]),
    }
}

/// Mueve la mano `mano` desde el agarre `agarre` hasta que el filtro se asienta.
fn asentada(agarre: Mat3, mano: Angulos) -> Salida {
    let mut m = Mano::default();
    assert!(m.paso(&lectura(agarre), 10.0, false).unwrap().centrada);
    let movida = lectura(por(rotacion(mano), agarre));
    let mut s = m.paso(&movida, 10.0, false).unwrap();
    for _ in 0..200 {
        s = m.paso(&movida, 10.0, false).unwrap();
    }
    s
}

fn agarres() -> [Mat3; 4] {
    [
        UNO,
        // De costado, como una pistola.
        [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
        // Parado, con los botones hacia el jugador.
        [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        // Con la punta algo levantada.
        rotacion([0.0, -30.0 * GRADO]),
    ]
}

#[test]
fn sigue_a_la_mano_con_cualquier_agarre() {
    for (i, agarre) in agarres().into_iter().enumerate() {
        for (g, c) in [
            (20.0, 0.0),
            (-20.0, 0.0),
            (0.0, 15.0),
            (0.0, -15.0),
            (12.0, -9.0),
        ] {
            let [giro, cabeceo] = asentada(agarre, [g * GRADO, c * GRADO]).mano;
            assert!(
                (giro / GRADO - g).abs() < 0.6,
                "agarre {i}: giro {g} dio {}",
                giro / GRADO
            );
            assert!(
                (cabeceo / GRADO - c).abs() < 0.6,
                "agarre {i}: cabeceo {c} dio {}",
                cabeceo / GRADO
            );
        }
    }
}

#[test]
fn no_depende_de_hacia_donde_mira_el_jugador() {
    for rumbo in [0.0f32, 90.0, 179.0, -100.0] {
        let agarre = rotacion([rumbo * GRADO, 0.0]);
        let movida = lectura(rotacion([(rumbo + 10.0) * GRADO, 0.0]));
        let mut m = Mano::default();
        m.paso(&lectura(agarre), 10.0, false);
        for _ in 0..200 {
            m.paso(&movida, 10.0, false);
        }
        assert!((m.filtrada[0] / GRADO - 10.0).abs() < 0.6);
    }
}

#[test]
fn se_frena_en_el_limite_y_mueve_la_camara() {
    let s = asentada(UNO, [50.0 * GRADO, 0.0]);
    assert!(cerca(s.mano[0], LIMITE[0]) && cerca(s.camara, CAMARA[1]));
    assert!(cerca(
        asentada(UNO, [-50.0 * GRADO, 0.0]).camara,
        -CAMARA[1]
    ));
    assert_eq!(asentada(UNO, [20.0 * GRADO, 0.0]).camara, 0.0);
    assert!(cerca(asentada(UNO, [0.0, 40.0 * GRADO]).mano[1], LIMITE[1]));
}

#[test]
fn la_mano_en_descanso_no_apunta_ni_gira() {
    for mano in [[0.0, 80.0 * GRADO], [100.0 * GRADO, 0.0]] {
        let s = asentada(UNO, mano);
        assert!(cerca(s.mano[0], 0.0) && cerca(s.mano[1], 0.0) && s.camara == 0.0);
    }
}

#[test]
fn recentra_a_pedido_y_tras_un_hueco() {
    let movida = lectura(rotacion([20.0 * GRADO, 10.0 * GRADO]));
    for (ms, pedido) in [(10.0, true), (1500.0, false)] {
        let mut m = Mano::default();
        m.paso(&lectura(UNO), 10.0, false);
        m.paso(&movida, 10.0, false);
        assert!(m.filtrada[0] > 0.0);
        let s = m.paso(&movida, ms, pedido).unwrap();
        assert!(s.centrada && s.mano[0] == 0.0);
    }
}

#[test]
fn el_temblor_no_mueve_el_arma() {
    assert_eq!(asentada(UNO, [0.3 * GRADO, -0.3 * GRADO]).mano, [0.0, 0.0]);
}

#[test]
fn reconoce_la_matriz_escrita_al_reves() {
    let agarre = rotacion([40.0 * GRADO, -30.0 * GRADO]);
    let al_reves = |al_mundo: Mat3| {
        let bien = lectura(al_mundo);
        Muestra {
            direccion: traspuesta(bien.direccion),
            ..bien
        }
    };
    let mut m = Mano::default();
    m.paso(&al_reves(agarre), 10.0, false);
    assert!(m.traspuesta());
    let movida = al_reves(por(
        rotacion([50.0 * GRADO, 0.0]),
        rotacion([0.0, -30.0 * GRADO]),
    ));
    for _ in 0..200 {
        m.paso(&movida, 10.0, false);
    }
    assert!((m.filtrada[0] / GRADO - 10.0).abs() < 0.7);
}

#[test]
fn una_lectura_rota_no_se_usa() {
    let mut m = Mano::default();
    let mut rota = lectura(UNO);
    rota.direccion[1][1] = f32::NAN;
    assert!(m.paso(&rota, 10.0, false).is_none());
    rota.direccion = [[0.0; 3]; 3];
    assert!(m.paso(&rota, 10.0, false).is_none());
}

/// `Bip01 Spine2` de primera persona, tal como está en el esqueleto del juego.
const SPINE2: Mat3 = [[0.0, 0.0, -1.0], [-0.18, 0.984, 0.0], [0.984, 0.18, 0.0]];

#[test]
fn el_hueso_gira_alrededor_de_la_vista() {
    let vista = rotacion([70.0 * GRADO, 20.0 * GRADO]);
    let padre = por(vista, rotacion([5.0 * GRADO, 8.0 * GRADO]));
    let mano = [30.0 * GRADO, -12.0 * GRADO];
    let m = rotacion_del_hueso(vista, padre, SPINE2, mano).unwrap();
    let antes = por(padre, SPINE2);
    let despues = por(antes, m);
    let esperado = por(por(por(vista, rotacion(mano)), traspuesta(vista)), antes);
    assert!(iguales(despues, esperado));
    assert!(iguales(
        rotacion_del_hueso(vista, padre, SPINE2, [0.0; 2]).unwrap(),
        UNO
    ));
    assert!(rotacion_del_hueso([[0.0; 3]; 3], padre, SPINE2, mano).is_none());
}

/// Los signos del juego: girar a la derecha suma en el eje x del hueso y mirar abajo resta en z.
#[test]
fn coincide_con_los_ejes_del_pulso() {
    let recto = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let (s, c) = (20.0 * GRADO).sin_cos();
    let giro = rotacion_del_hueso(UNO, UNO, recto, [20.0 * GRADO, 0.0]).unwrap();
    assert!(iguales(giro, [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]));
    let abajo = rotacion_del_hueso(UNO, UNO, recto, [0.0, 20.0 * GRADO]).unwrap();
    assert!(iguales(abajo, [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]));
}

/// La bala va adonde apunta el arma, también mirando arriba o abajo.
#[test]
fn la_bala_sigue_al_arma() {
    for mirada in [-60.0f32, 0.0, 45.0] {
        let mano = [25.0 * GRADO, 10.0 * GRADO];
        let [giro, cabeceo] = angulos_de_tiro(mirada * GRADO, mano);
        let arma = aplicar_a(
            por(rotacion([0.0, mirada * GRADO]), rotacion(mano)),
            [0.0, 1.0, 0.0],
        );
        let bala = aplicar_a(rotacion([giro, cabeceo]), [0.0, 1.0, 0.0]);
        assert!((0..3).all(|i| cerca(arma[i], bala[i])));
    }
    let [giro, cabeceo] = angulos_de_tiro(0.3, [0.0; 2]);
    assert!(cerca(giro, 0.0) && cerca(cabeceo, 0.3));
}

#[test]
fn el_estado_compartido_distingue_nada_de_cero() {
    let c = Celda::nueva();
    assert_eq!(c.leer(), None);
    c.poner(Some([0.0, -0.25]));
    assert_eq!(c.leer(), Some([0.0, -0.25]));
    c.poner(None);
    assert_eq!(c.leer(), None);
    assert!(!activa());
}
