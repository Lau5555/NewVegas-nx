//! Los últimos mensajes de la esquina, para releerlos desde «Comodidad».
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

const CUANTOS: usize = 8;
/// Lo más largo que se guarda de cada uno, y de todos juntos: tienen que entrar en un cuadro del juego.
const LARGO: usize = 160;
const TOTAL: usize = 700;

/// En la letra del juego, sin el cero del final.
static ULTIMOS: Mutex<VecDeque<Vec<u8>>> = Mutex::new(VecDeque::new());

/// Uno repetido no ocupa otro lugar: pasa a ser el último.
pub fn anotar(texto: &[u8]) {
    let texto = texto[..texto.len().min(LARGO)].trim_ascii();
    if texto.is_empty() {
        return;
    }
    let mut lista = ULTIMOS.lock().unwrap_or_else(PoisonError::into_inner);
    let repetido = lista.iter().position(|t| t == texto).and_then(|i| lista.remove(i));
    if repetido.is_none() && lista.len() == CUANTOS {
        lista.pop_front();
    }
    lista.push_back(repetido.unwrap_or_else(|| texto.to_vec()));
}

/// Los que entran, del más nuevo al más viejo, uno por renglón; vacío si no hubo ninguno.
pub fn juntos() -> Vec<u8> {
    let lista = ULTIMOS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut todo = Vec::new();
    for texto in lista.iter().rev() {
        if todo.len() + texto.len() + 3 > TOTAL {
            break;
        }
        if !todo.is_empty() {
            todo.push(b'\n');
        }
        todo.extend(b"- ");
        todo.extend(texto);
    }
    todo
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quedan_los_ultimos_sin_repetir_y_entran_en_el_cuadro() {
        assert!(juntos().is_empty());
        anotar(b"  ");
        assert!(juntos().is_empty());
        for n in 0..12 {
            anotar(format!("mensaje {n}").as_bytes());
        }
        anotar(b"mensaje 9 ");
        let todo = String::from_utf8(juntos()).unwrap();
        let renglones: Vec<_> = todo.lines().collect();
        assert_eq!(renglones.len(), CUANTOS);
        assert_eq!(renglones[..3], ["- mensaje 9", "- mensaje 11", "- mensaje 10"]);
        for n in 0..CUANTOS as u8 {
            anotar(&[b'a' + n; 400]);
        }
        let todo = juntos();
        assert!(todo.len() <= TOTAL && todo.len() > LARGO && todo.starts_with(b"- h"));
    }
}
