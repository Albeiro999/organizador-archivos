//! Las pantallas, usadas como las usa una persona: se busca lo que dice y se aprieta.

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{vec2, Context, Key, Modifiers, Rect, Theme};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};

use super::Pantallas;
use crate::ajustes::Letra;
use crate::modelo::pruebas::{quieto, Banco};
use crate::modelo::{Modelo, Seccion};
use crate::ui;

struct Mesa(Harness<'static, (Pantallas, Banco)>);

impl Mesa {
    /// Una ventana de ese tamaño con lo que haya en el banco.
    fn nueva(mut b: Banco, ancho: f32, alto: f32) -> Mesa {
        b.arrancar();
        let mut mesa = Mesa(
            Harness::builder()
                .with_size(vec2(ancho, alto))
                .with_theme(Theme::Light)
                .with_max_steps(60)
                .with_context_setup(|ctx: &Context| ui::instalar(ctx, false))
                .build_ui_state(
                    |ui, (p, b)| {
                        b.m().tick(Instant::now());
                        p.mostrar(ui, b.m());
                    },
                    (Pantallas::nuevas("Dibuja con nada".into()), b),
                ),
        );
        mesa.quieta();
        mesa
    }

    fn m(&mut self) -> &mut Modelo {
        self.0.state_mut().1.m()
    }

    /// Sigue dibujando hasta que se cumpla.
    #[track_caller]
    fn hasta(&mut self, que: &str, mut f: impl FnMut(&mut Self) -> bool) {
        let limite = Instant::now() + Duration::from_secs(10);
        while !f(self) {
            assert!(
                Instant::now() < limite,
                "nunca pasó: {que}. Se ve:\n{}",
                self.todo().join("\n")
            );
            self.0.step();
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Hasta que no quede nada por hacer ni por dibujar.
    #[track_caller]
    fn quieta(&mut self) {
        self.0.step();
        self.hasta("quedarse quieta", |x| quieto(x.m()));
        self.0.run_ok();
    }

    /// Todo lo que se lee.
    fn todo(&self) -> Vec<String> {
        self.nodos().into_iter().map(|n| n.0).collect()
    }

    /// Lo que se lee, el lugar que ocupa y si es algo que se aprieta o se escribe.
    fn nodos(&self) -> Vec<(String, Rect, bool)> {
        use eframe::egui::accesskit::Role;
        let mut v = Vec::new();
        for n in self.0.root().children_recursive() {
            let a = n.accesskit_node();
            let texto = a.label().or_else(|| a.value()).unwrap_or_default();
            let sirve = match a.role() {
                Role::Label | Role::Heading | Role::Status => false,
                Role::GenericContainer | Role::Window | Role::Image => continue,
                _ => true,
            };
            if !texto.is_empty() && !a.is_hidden() && a.raw_bounds().is_some() {
                v.push((texto, n.rect(), sirve));
            }
        }
        v
    }

    fn dice(&self, que: &str) -> bool {
        self.0.query_all_by_label_contains(que).next().is_some()
    }

    #[track_caller]
    fn esperar(&mut self, que: &str) {
        self.hasta(&format!("que diga «{que}»"), |x| x.dice(que));
        self.quieta();
    }

    #[track_caller]
    fn boton<'a>(&'a self, que: &'a str) -> Node<'a> {
        self.0.get_by(move |n| {
            n.label().as_deref() == Some(que) && n.role() != eframe::egui::accesskit::Role::Label
        })
    }

    /// Aprieta lo que dice eso y espera.
    #[track_caller]
    fn tocar(&mut self, que: &str) {
        self.boton(que).click();
        self.quieta();
    }

    fn tecla(&mut self, modificador: Modifiers, tecla: Key) {
        self.0.key_press_modifiers(modificador, tecla);
        self.quieta();
    }

    /// Lo que tiene el foco.
    fn foco(&self) -> Option<String> {
        self.0
            .root()
            .children_recursive()
            .find(|n| n.accesskit_node().is_focused())
            .and_then(|n| {
                let a = n.accesskit_node();
                a.label().or_else(|| a.value())
            })
    }

    /// Nada se encima con otra cosa ni queda cortado por el borde de la ventana.
    #[track_caller]
    fn todo_en_su_lugar(&mut self, donde: &str) {
        self.quieta();
        let ventana = self.0.ctx.content_rect();
        let nodos = self.nodos();
        for (t, r, _) in &nodos {
            assert!(
                r.left() >= -0.5 && r.right() <= ventana.right() + 0.5,
                "{donde}: «{t}» se sale de la ventana: {r:?}"
            );
        }
        for (i, (a, ra, control)) in nodos.iter().enumerate() {
            for (b, rb, otro) in &nodos[i + 1..] {
                let juntos = ra.shrink(1.0).intersect(rb.shrink(1.0));
                // Un control dentro de una fila se aprieta también un poco más allá de su borde.
                let borde = if *control && *otro { 6.0 } else { 1.0 };
                let uno_en_otro =
                    ra.expand(borde).contains_rect(*rb) || rb.expand(borde).contains_rect(*ra);
                assert!(
                    !juntos.is_positive() || uno_en_otro,
                    "{donde}: «{a}» {ra:?} se encima con «{b}» {rb:?}"
                );
            }
        }
    }
}

fn hay(d: &Path, r: &str) -> bool {
    d.join(r).exists()
}

#[test]
fn ordenar_y_volver_atras_con_el_mouse() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Downloads", &["a.jpg", "b.pdf", "c.mp3", "d.jpg"]);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.esperar("¿Qué carpeta ordenamos?");
    x.0.get_by_label_contains("Descargas, 4 archivos sueltos")
        .click();
    x.quieta();
    assert!(x.dice("4 archivos sueltos") && x.dice("Quedarían guardados en 3 carpetas"));
    assert!(!hay(&d, "PDF"), "mirar no mueve nada");
    x.tocar("Ordenar 4 archivos");
    x.esperar("Listo, 4 archivos en su lugar");
    assert!(hay(&d, "Imágenes/a.jpg") && hay(&d, "PDF/b.pdf"));
    x.tocar("Deshacer");
    x.esperar("Volvieron 4 archivos a su lugar");
    assert!(hay(&d, "a.jpg") && !hay(&d, "PDF"));
}

#[test]
fn todo_se_puede_hacer_con_el_teclado() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.pdf", "c.xml"]);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.esperar("Descargas, 3");
    let nada = Modifiers::NONE;
    llegar(&mut x, "Descargas, 3");
    x.tecla(nada, Key::Enter);
    x.esperar("Quedarían guardados");
    llegar(&mut x, "Ordenar 3 archivos");
    x.tecla(nada, Key::Space);
    x.esperar("Listo, 3 archivos en su lugar");
    assert!(hay(&d, "Imágenes/a.jpg"));
    x.tecla(Modifiers::COMMAND, Key::Z);
    x.esperar("Volvieron 3 archivos");
    assert!(hay(&d, "a.jpg"));
    // Las secciones, por número.
    for (tecla, s) in [
        (Key::Num2, Seccion::Automatico),
        (Key::Num3, Seccion::Copias),
        (Key::Num4, Seccion::Historial),
        (Key::Num5, Seccion::Ajustes),
        (Key::Num1, Seccion::Ordenar),
    ] {
        x.tecla(Modifiers::COMMAND, tecla);
        assert_eq!(x.m().seccion(), s);
    }
    x.tecla(Modifiers::COMMAND, Key::F);
    assert_eq!(x.foco().as_deref(), Some("Buscar un archivo"));
    x.tecla(Modifiers::COMMAND, Key::Plus);
    assert_eq!(x.m().ajustes().letra, Letra::Grande);
    x.tecla(Modifiers::COMMAND, Key::Equals);
    x.tecla(Modifiers::COMMAND, Key::Plus);
    assert_eq!(x.m().ajustes().letra, Letra::MasGrande);
    x.tecla(Modifiers::COMMAND, Key::Num0);
    assert_eq!(x.m().ajustes().letra, Letra::Normal);
}

#[test]
fn preguntar_antes_no_se_contesta_sin_querer() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg"]);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    x.tocar("Ordenar 2 archivos");
    x.esperar("Listo, 2 archivos");
    fs::write(d.join("a.jpg"), "otro").unwrap();
    x.tocar("Deshacer");
    x.hasta("que pregunte", |x| x.m().dialogo().is_some());
    x.0.run_ok();
    assert_eq!(x.foco().as_deref(), Some("Dejar como está"));
    // Escape es no hacer nada, y Enter recién abierto también.
    x.tecla(Modifiers::NONE, Key::Escape);
    assert!(x.m().dialogo().is_none() && !hay(&d, "b.jpg"));
    x.tocar("Deshacer");
    x.hasta("que pregunte de nuevo", |x| x.m().dialogo().is_some());
    x.0.run_ok();
    x.tecla(Modifiers::NONE, Key::Enter);
    assert!(x.m().dialogo().is_none() && !hay(&d, "b.jpg"));
}

#[test]
fn mandar_un_archivo_a_otra_carpeta() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.xml", "b.xml", "c.pdf"]);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    x.0.get_by_label_contains("Buscar un archivo").focus();
    x.0.get_by_label_contains("Buscar un archivo")
        .type_text("a.xml");
    x.quieta();
    x.esperar("1 archivo encontrado");
    x.tocar("Más opciones para a.xml");
    x.0.get_by_label_contains("Mandar a otra carpeta").click();
    x.quieta();
    x.esperar("¿A qué carpeta va?");
    x.boton("O escribí otra").focus();
    x.boton("O escribí otra").type_text("Casa/Facturas");
    x.quieta();
    x.tecla(Modifiers::NONE, Key::Enter);
    x.esperar("Siempre así");
    x.tocar("Siempre así");
    assert_eq!(x.m().ajustes().reglas.len(), 1);
    x.tocar("Ordenar 3 archivos");
    x.esperar("Listo, 3 archivos");
    assert!(hay(&d, "Casa/Facturas/a.xml") && hay(&d, "Casa/Facturas/b.xml"));
}

/// Con Tab se pasa por todo lo que se puede usar, sin quedarse trabado, y siempre se ve dónde
/// está uno.
#[track_caller]
fn se_recorre_con_tab(x: &mut Mesa, donde: &str) {
    x.quieta();
    x.0.ctx
        .memory_mut(|m| m.focused().into_iter().for_each(|i| m.surrender_focus(i)));
    x.0.run_ok();
    let deberia: Vec<_> = x.0.ctx.viewport(|v| {
        let w = &v.prev_pass.widgets;
        let todos = w.layers().flat_map(|(_, w)| w);
        todos
            .filter(|w| w.enabled && w.sense.is_focusable())
            .map(|w| w.id)
            .collect()
    });
    assert!(deberia.len() > 5, "{donde}: casi nada recibe el foco");
    let mut paso = Vec::new();
    for _ in 0..300 {
        x.0.key_press_modifiers(Modifiers::NONE, Key::Tab);
        x.0.run_ok();
        let Some(id) = x.0.ctx.memory(|m| m.focused()) else {
            break;
        };
        let r = x.0.ctx.read_response(id).unwrap();
        assert!(
            r.interact_rect.is_positive(),
            "{donde}: el foco está en algo que no se ve: {:?} {:?}",
            x.foco(),
            r.rect
        );
        if paso.first() == Some(&id) {
            break;
        }
        assert!(
            !paso.contains(&id),
            "{donde}: Tab da vueltas en {:?}",
            x.foco()
        );
        paso.push(id);
    }
    let falta: Vec<_> = deberia
        .iter()
        .filter(|id| !paso.contains(id))
        .filter_map(|id| x.0.ctx.read_response(*id))
        .map(|r| r.rect)
        .collect();
    assert!(
        falta.is_empty(),
        "{donde}: con Tab no se llega a {falta:?} (se pasó por {} de {})",
        paso.len(),
        deberia.len()
    );
}

#[test]
fn con_tab_se_llega_a_todo() {
    let mut b = Banco::nuevo();
    let nombres: Vec<String> = (0..40).map(|i| format!("{i}.jpg")).collect();
    let mut nombres: Vec<&str> = nombres.iter().map(String::as_str).collect();
    nombres.extend(["b.pdf", "c.xml", "x.lnk"]);
    let d = b.carpeta("d", &nombres);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    se_recorre_con_tab(&mut x, "inicio");
    x.m().abrir(&d);
    se_recorre_con_tab(&mut x, "una carpeta");
    x.m().ordenar(false);
    se_recorre_con_tab(&mut x, "el resultado");
    for s in [
        Seccion::Automatico,
        Seccion::Copias,
        Seccion::Historial,
        Seccion::Ajustes,
    ] {
        x.m().ir_a(s);
        se_recorre_con_tab(&mut x, &format!("{s:?}"));
    }
}

/// Aprieta Tab hasta llegar a algo que empieza así.
#[track_caller]
fn llegar(x: &mut Mesa, que: &str) {
    let mut camino = Vec::new();
    for _ in 0..60 {
        x.tecla(Modifiers::NONE, Key::Tab);
        let f = x.foco().unwrap_or_default();
        if f.starts_with(que) {
            return;
        }
        camino.push(f);
    }
    panic!("con Tab no se llega a «{que}»: {camino:#?}");
}

#[test]
fn en_las_listas_se_anda_con_las_flechas() {
    let mut b = Banco::nuevo();
    let nombres: Vec<String> = (10..210).map(|i| format!("{i}.jpg")).collect();
    let mut nombres: Vec<&str> = nombres.iter().map(String::as_str).collect();
    nombres.extend(["b.pdf", "c.xml", "d.xml"]);
    let d = b.carpeta("d", &nombres);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    let ninguna = Modifiers::NONE;
    let se_ve = |x: &Mesa| {
        let id = x.0.ctx.memory(|m| m.focused()).expect("nada tiene el foco");
        let r = x.0.ctx.read_response(id).unwrap();
        assert!(
            r.interact_rect.contains_rect(r.rect),
            "{:?} no se ve",
            x.foco()
        );
    };
    // En los archivos: el que sigue, los de más abajo, el último y otra vez el primero.
    let primero = x.boton("10.jpg").accesskit_node().id();
    x.0.ctx
        .memory_mut(|m| m.focused().into_iter().for_each(|i| m.surrender_focus(i)));
    llegar(&mut x, "10.jpg");
    assert_eq!(x.boton("10.jpg").accesskit_node().id(), primero);
    for (tecla, llega) in [
        (Key::ArrowDown, "11.jpg"),
        (Key::ArrowDown, "12.jpg"),
        (Key::ArrowUp, "11.jpg"),
        (Key::End, "209.jpg"),
        (Key::ArrowDown, "209.jpg"),
        (Key::ArrowUp, "208.jpg"),
        (Key::Home, "10.jpg"),
        (Key::ArrowUp, "10.jpg"),
    ] {
        x.tecla(ninguna, tecla);
        assert_eq!(x.foco().as_deref(), Some(llega), "con {tecla:?}");
        se_ve(&x);
    }
    x.tecla(ninguna, Key::PageDown);
    let f = x.foco().unwrap();
    assert!(f.ends_with(".jpg") && f != "10.jpg", "{f}");
    se_ve(&x);
    // Con Espacio se saca y se vuelve a poner.
    x.tecla(ninguna, Key::Space);
    assert!(x.dice("Ordenar 202 archivos"));
    x.tecla(ninguna, Key::Space);
    assert!(x.dice("Ordenar 203 archivos"));
    // Tab va a sus opciones y después sale de la lista.
    x.tecla(ninguna, Key::Tab);
    assert_eq!(x.foco(), Some(format!("Más opciones para {f}")));
    x.tecla(ninguna, Key::ArrowDown);
    let g = x.foco().unwrap();
    assert!(
        g.starts_with("Más opciones para ") && !g.ends_with(&f),
        "{g}"
    );
    x.tecla(ninguna, Key::Tab);
    assert_eq!(x.foco().as_deref(), Some("Ordenar 203 archivos"));

    // En las carpetas: con las flechas se ve lo que va a cada una.
    llegar(&mut x, "Imágenes");
    x.tecla(ninguna, Key::ArrowDown);
    let f = x.foco();
    assert_eq!(f.as_deref(), Some("Documentos, 2 archivos"));
    assert!(x.dice("c.xml") && !x.dice("10.jpg"));
    x.tecla(ninguna, Key::End);
    x.tecla(ninguna, Key::Home);
    assert!(x.foco().unwrap().starts_with("Imágenes") && x.dice("10.jpg"));
}

#[test]
fn la_carpeta_de_destino_se_elige_con_las_flechas() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.xml", "c.pdf"]);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    x.0.get_by_label_contains("PDF, 1 archivo").click();
    x.quieta();
    x.tocar("Más opciones para c.pdf");
    x.0.get_by_label_contains("Mandar a otra carpeta").click();
    x.quieta();
    x.esperar("¿A qué carpeta va?");
    // Empieza en donde está y Enter ahí mismo no cambia nada.
    let de_antes = x.foco().unwrap();
    assert_eq!(de_antes, "PDF");
    x.tecla(Modifiers::NONE, Key::ArrowDown);
    let abajo = x.foco().unwrap();
    x.tecla(Modifiers::NONE, Key::ArrowRight);
    let destino = x.foco().unwrap();
    assert!(abajo != de_antes && destino != abajo && destino != de_antes);
    x.tecla(Modifiers::NONE, Key::Enter);
    x.tocar("Ordenar 2 archivos");
    x.esperar("Listo, 2 archivos");
    assert!(hay(&d, &format!("{destino}/c.pdf")), "{destino}");
}

/// Las pantallas en ventanas de distinto ancho: nada se encima ni se corta.
#[track_caller]
fn revisar_lugares(letra: Letra) {
    for ancho in [720.0, 860.0, 1000.0, 1180.0, 1600.0] {
        let mut b = Banco::nuevo();
        let largo = "un nombre que no entra en ningún renglón de la ventana aunque se la agrande \
                     todo lo que da la pantalla más ancha.pdf";
        let d = b.carpeta(
            "Una carpeta con un nombre bastante largo",
            &["a.jpg", largo, "c.xml", "acceso.lnk", "e.mp3", "f.zip"],
        );
        let otra = b.carpeta("Escritorio", &["x.jpg", "y.pdf"]);
        b.conocida("Descargas", &d);
        b.conocida("Escritorio", &otra);
        // Bien alta, para que entre todo sin desplazar nada.
        let mut x = Mesa::nueva(b, ancho, 2400.0);
        x.m().cambiar_ajustes(|a| a.letra = letra);
        let donde = |que: &str| format!("{que}, {ancho} de ancho, letra {letra:?}");
        x.todo_en_su_lugar(&donde("inicio"));
        x.m().abrir(&d);
        x.todo_en_su_lugar(&donde("una carpeta"));
        x.m().abrir(&otra);
        x.todo_en_su_lugar(&donde("dos carpetas"));
        x.m().ordenar(true);
        x.todo_en_su_lugar(&donde("el resultado"));
        for s in [
            Seccion::Automatico,
            Seccion::Copias,
            Seccion::Historial,
            Seccion::Ajustes,
        ] {
            x.m().ir_a(s);
            x.todo_en_su_lugar(&donde(&format!("{s:?}")));
        }
    }
}

#[test]
fn nada_se_encima() {
    revisar_lugares(Letra::Normal);
}

#[test]
fn nada_se_encima_con_letra_grande() {
    revisar_lugares(Letra::Grande);
}

#[test]
fn nada_se_encima_con_letra_mas_grande() {
    revisar_lugares(Letra::MasGrande);
}
