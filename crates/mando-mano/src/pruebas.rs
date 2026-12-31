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
    assert!(cerca(s.mano[0], LIMITE[0]) && cerca(s.camara[0], CAMARA[0][1]));
    assert!(cerca(
        asentada(UNO, [-50.0 * GRADO, 0.0]).camara[0],
        -CAMARA[0][1]
    ));
    assert_eq!(asentada(UNO, [15.0 * GRADO, 10.0 * GRADO]).camara, [0.0; 2]);
    let abajo = asentada(UNO, [0.0, 40.0 * GRADO]);
    assert!(cerca(abajo.mano[1], LIMITE[1]) && cerca(abajo.camara[1], CAMARA[1][1]));
    let arriba = asentada(UNO, [0.0, -60.0 * GRADO]);
    assert!(cerca(arriba.camara[1], -CAMARA[1][1]) && arriba.camara[0] == 0.0);
}

#[test]
fn la_mano_en_descanso_no_apunta_ni_gira() {
    for mano in [[0.0, 80.0 * GRADO], [100.0 * GRADO, 0.0]] {
        let s = asentada(UNO, mano);
        assert!(cerca(s.mano[0], 0.0) && cerca(s.mano[1], 0.0) && s.camara == [0.0; 2]);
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
    let m = rotacion_del_hueso(vista, padre, SPINE2, mano, 0.0).unwrap();
    let antes = por(padre, SPINE2);
    let despues = por(antes, m);
    let esperado = por(por(por(vista, rotacion(mano)), traspuesta(vista)), antes);
    assert!(iguales(despues, esperado));
    assert!(iguales(
        rotacion_del_hueso(vista, padre, SPINE2, [0.0; 2], 0.0).unwrap(),
        UNO
    ));
    assert!(rotacion_del_hueso([[0.0; 3]; 3], padre, SPINE2, mano, 0.0).is_none());
}

/// Los signos del juego: girar a la derecha suma en el eje x del hueso y mirar abajo resta en z.
#[test]
fn coincide_con_los_ejes_del_pulso() {
    let recto = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let (s, c) = (20.0 * GRADO).sin_cos();
    let giro = rotacion_del_hueso(UNO, UNO, recto, [20.0 * GRADO, 0.0], 0.0).unwrap();
    assert!(iguales(giro, [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]));
    let abajo = rotacion_del_hueso(UNO, UNO, recto, [0.0, 20.0 * GRADO], 0.0).unwrap();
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

#[test]
fn quieto_no_empuja_y_empujar_adelante_da_positivo() {
    for agarre in agarres() {
        let mut m = Mano::default();
        let s = m.paso(&lectura(agarre), 10.0, false).unwrap();
        assert!(cerca(s.empuje, 0.0) && cerca(s.sacudida, 0.0));
        let mut empujada = lectura(agarre);
        // Medio g hacia donde apunta: el sensor marca lo contrario.
        let frente = m.centro.unwrap().frente;
        empujada.aceleracion =
            aplicar_a(empujada.direccion, [-0.5 * frente[0], -0.5 * frente[1], -1.0]);
        let s = m.paso(&empujada, 10.0, false).unwrap();
        assert!(cerca(s.empuje, 0.5) && cerca(s.sacudida, 0.5) && s.vuelta < 0.01);
    }
}

#[test]
fn mide_cuanto_giro_entre_lecturas() {
    let mut m = Mano::default();
    m.paso(&lectura(UNO), 10.0, false);
    let s = m.paso(&lectura(rotacion([0.2, 0.0])), 10.0, false).unwrap();
    assert!(cerca(s.vuelta, 0.2));
}

#[test]
fn el_otro_brazo_sigue_solo_a_su_mano() {
    let vista = rotacion([70.0 * GRADO, 20.0 * GRADO]);
    let quieto = por(rotacion([5.0 * GRADO, 8.0 * GRADO]), SPINE2);
    let (puesta, izquierda) = ([0.3, -0.1], [-0.2, 0.15]);
    // El padre, tal como quedó con la derecha puesta.
    let padre = por(vista, por(rotacion(puesta), quieto));
    let m = rotacion_del_otro_brazo(vista, padre, UNO, puesta, puesta, izquierda).unwrap();
    assert!(iguales(por(padre, m), por(vista, por(rotacion(izquierda), quieto))));
    assert!(rotacion_del_otro_brazo(vista, [[0.0; 3]; 3], UNO, puesta, puesta, izquierda).is_none());
}

#[test]
fn lo_agarrado_va_hacia_donde_apunta_la_mano() {
    let d = desviar([0.0, 1.0, 0.0], [0.3, 0.0]);
    assert!(cerca(d[0], 0.3f32.sin()) && cerca(d[1], 0.3f32.cos()) && cerca(d[2], 0.0));
    assert!(desviar([1.0, 0.0, 0.0], [0.0, 0.2])[2] < -0.19);
    let igual = desviar([0.6, 0.0, 0.8], [0.0; 2]);
    assert!(cerca(igual[0], 0.6) && cerca(igual[2], 0.8));
    assert_eq!(desviar([0.0; 3], [0.2, 0.2]), [0.0; 3]);
}

/// Gira la muñeca `ladeo` grados, con la mano apuntando a `mano`.
fn ladeada(agarre: Mat3, mano: Angulos, ladeo: f32) -> Salida {
    let mut m = Mano::default();
    m.paso(&lectura(agarre), 10.0, false);
    let movida = lectura(por(por(rotacion(mano), ladeado(ladeo * GRADO)), agarre));
    (0..200).map(|_| m.paso(&movida, 10.0, false).unwrap()).last().unwrap()
}

#[test]
fn girar_la_muneca_ladea_sin_mover_la_punteria() {
    for agarre in agarres() {
        for mano in [[0.0; 2], [15.0 * GRADO, -10.0 * GRADO]] {
            let derecho = ladeada(agarre, mano, 0.0);
            assert_eq!(derecho.ladeo, 0.0, "apuntar no ladea");
            for (gira, espera) in [(30.0, 30.0), (-30.0, -30.0), (3.0, 0.0), (8.0, 6.0), (80.0, 80.0), (-170.0, -170.0)] {
                let s = ladeada(agarre, mano, gira);
                assert!((s.ladeo / GRADO - espera).abs() < 0.2, "{gira} dio {}", s.ladeo / GRADO);
                assert!(cerca(s.mano[0], derecho.mano[0]) && cerca(s.mano[1], derecho.mano[1]));
            }
        }
    }
}

#[test]
fn la_muneca_da_la_vuelta_entera_sin_saltos() {
    for lado in [1.0, -1.0] {
        let mut m = Mano::default();
        m.paso(&lectura(UNO), 10.0, false);
        let mut antes = 0.0;
        for gira in 0..=720 {
            let s = m.paso(&lectura(ladeado(lado * gira as f32 * GRADO)), 10.0, false).unwrap();
            let paso = media_vuelta(s.ladeo - antes) * lado / GRADO;
            assert!((-0.01..4.0).contains(&paso), "{gira}: {paso}");
            antes = s.ladeo;
        }
        for _ in 0..200 {
            m.paso(&lectura(UNO), 10.0, false);
        }
        assert_eq!(m.ladeo, 0.0, "y vuelve a quedar derecha");
    }
}

#[test]
fn para_golpear_la_mano_llega_mas_lejos() {
    let hasta = |amplio: bool| {
        let mut m = Mano::default();
        m.poner_amplio(amplio);
        m.paso(&lectura(UNO), 10.0, false);
        let lejos = lectura(rotacion([60.0 * GRADO, 0.0]));
        (0..200).map(|_| m.paso(&lejos, 10.0, false).unwrap()).last().unwrap().mano[0]
    };
    assert!(cerca(hasta(false), LIMITE[0]) && cerca(hasta(true), LIMITE[0] * 1.6));
}

/// El cañón apunta a lo mismo, la mano no se corre y la derecha del arma baja.
#[test]
fn el_arma_se_ladea_sobre_la_mano() {
    let vista = rotacion([70.0 * GRADO, 20.0 * GRADO]);
    let padre = por(rotacion([75.0 * GRADO, 0.0]), rotacion([0.0, 10.0 * GRADO]));
    let (mano, ladeo) = ([10.0 * GRADO, -5.0 * GRADO], 40.0 * GRADO);
    let hueso = por(padre, hueso_exacto());
    let recto = por(hueso, rotacion_del_hueso(vista, padre, hueso_exacto(), mano, 0.0).unwrap());
    let girado = por(hueso, rotacion_del_hueso(vista, padre, hueso_exacto(), mano, ladeo).unwrap());
    let arma = por(vista, rotacion(mano));
    // Lo que en el arma recta mira adelante, y a la derecha, dónde queda.
    let queda = |v: Vec3| aplicar_a(girado, traer(recto, aplicar_a(arma, v)));
    let adelante = aplicar_a(arma, [0.0, 1.0, 0.0]);
    assert!(queda([0.0, 1.0, 0.0]).iter().zip(adelante).all(|(a, b)| cerca(*a, b)));
    let derecha = traer(arma, queda([1.0, 0.0, 0.0]));
    assert!(cerca(derecha[0], ladeo.cos()) && cerca(derecha[2], -ladeo.sin()));
    let en_el_hueso = [12.0, -7.0, 21.0];
    let antes = llevar(recto, en_el_hueso);
    let corrido = corrido_del_ladeo(vista, mano, ladeo, antes);
    let despues = llevar(girado, en_el_hueso);
    assert!((0..3).all(|i| cerca(despues[i] + corrido[i], antes[i])));
}

/// Como [`SPINE2`] pero sin redondear: acá se comparan distancias.
fn hueso_exacto() -> Mat3 {
    por(por(rotacion([80.0 * GRADO, 5.0 * GRADO]), ladeado(85.0 * GRADO)), rotacion([10.0 * GRADO, 0.0]))
}

#[test]
fn el_brazo_gira_sobre_la_linea_a_la_mano() {
    let brazo = por(rotacion([30.0 * GRADO, 0.0]), hueso_exacto());
    let a_la_mano = [3.0, 20.0, -6.0];
    let m = ladeo_del_brazo(brazo, a_la_mano, 40.0 * GRADO).unwrap();
    let quieta = llevar(por(brazo, m), traer(brazo, a_la_mano));
    assert!(quieta.iter().zip(a_la_mano).all(|(a, b)| cerca(*a, b)));
    // Hacia el mismo lado que el arma: la derecha baja.
    let recta = ladeo_del_brazo(UNO, [0.0, 9.0, 0.0], 40.0 * GRADO).unwrap();
    assert!(iguales(recta, ladeado(40.0 * GRADO)));
    assert!(ladeo_del_brazo(brazo, [0.0; 3], 1.0).is_none());
    assert!(ladeo_del_brazo([[0.0; 3]; 3], a_la_mano, 1.0).is_none());
}

#[test]
fn la_sensibilidad_agranda_o_achica_el_giro_sin_pasar_el_limite() {
    let con = |por_grado: f32, giro: f32, cabeceo: f32| {
        let mut m = Mano::default();
        m.poner_sensibilidad(por_grado);
        m.paso(&lectura(UNO), 10.0, false);
        let movida = lectura(rotacion([giro * GRADO, cabeceo * GRADO]));
        (0..200).map(|_| m.paso(&movida, 10.0, false).unwrap()).last().unwrap()
    };
    for por_grado in [0.5, 1.0, 1.5, 2.0] {
        let [giro, cabeceo] = con(por_grado, 10.5, -8.5).mano;
        assert!((giro / GRADO - 10.0 * por_grado).abs() < 0.2, "{por_grado}: {}", giro / GRADO);
        assert!((cabeceo / GRADO + 8.0 * por_grado).abs() < 0.2, "{por_grado}: {}", cabeceo / GRADO);
        assert_eq!(con(por_grado, 0.3, -0.3).mano, [0.0; 2], "el temblor no se agranda");
        // Llega al límite y gira la vista entera antes de que la mano cuente como descansando.
        let s = con(por_grado, 74.0, 0.0);
        assert!(cerca(s.mano[0], LIMITE[0]) && cerca(s.camara[0], CAMARA[0][1]));
        let s = con(por_grado, 0.0, 49.0);
        assert!(cerca(s.mano[1], LIMITE[1]) && cerca(s.camara[1], CAMARA[1][1]));
    }
    assert_eq!(con(0.5, 30.0, 0.0).camara, [0.0; 2]);
    assert!(con(2.0, 11.0, 0.0).camara[0] > 0.0);
}

#[test]
fn soltar_la_mano_no_olvida_la_sensibilidad() {
    let mut m = Mano::default();
    m.poner_sensibilidad(2.0);
    m.soltar();
    assert_eq!(m.por_grado(), 2.0);
}

#[test]
fn la_mano_libre_se_ve_y_sigue_al_mando() {
    let vista = rotacion([0.7, -0.2]);
    let brazo = por(rotacion([-1.1, 0.9]), ladeado(0.6));
    let (hombro, propia) = ([-9.0, -4.0, -14.0], [28.0, 3.0, -5.0]);
    for mano in [[0.0, 0.0], [0.4, 0.0], [-0.3, 0.3]] {
        let giro = brazo_libre(vista, brazo, hombro, propia, mano).unwrap();
        let queda = aplicar_a(por(brazo, giro), propia);
        let lugar = aplicar_a(vista, aplicar_a(rotacion(mano), MANO_LIBRE));
        let hacia: Vec3 = std::array::from_fn(|i| lugar[i] - hombro[i]);
        let largo = |v: Vec3| punto(v, v).sqrt();
        assert!((largo(queda) - largo(propia)).abs() < 1e-3, "el brazo no se estira");
        assert!(punto(queda, hacia) / (largo(queda) * largo(hacia)) > 0.9999, "{mano:?}");
    }
    assert!(brazo_libre(vista, brazo, hombro, [0.0; 3], [0.0; 2]).is_none());
}
