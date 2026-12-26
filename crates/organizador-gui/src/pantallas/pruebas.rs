//! Las pantallas, usadas como las usa una persona: se busca lo que dice y se aprieta.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::accesskit::Role;
use eframe::egui::{vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, Rect, Theme};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};

use organizador_core::automatico::{Configuracion, Cuidado, Espera, Vigilante};
use organizador_core::controlador;
use organizador_core::historial::TipoOperacion;
use organizador_core::nucleo::{planificar, Modo, Opciones};
use organizador_core::reglas::{Accion, Regla};

use super::Pantallas;
use crate::ajustes::Letra;
use crate::modelo::pruebas::{quieto, Banco};
use crate::modelo::{Dialogo, Modelo, Seccion};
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

    /// Lo que se lee, el lugar que ocupa y si es algo que se aprieta o se escribe. Con un
    /// diálogo abierto, solo lo de él.
    fn nodos(&self) -> Vec<(String, Rect, bool)> {
        let mut v = Vec::new();
        let es_dialogo = |n: &Node| n.accesskit_node().role() == Role::AlertDialog;
        let raiz = self.0.root();
        let raiz = raiz.children_recursive().find(es_dialogo).unwrap_or(raiz);
        for n in raiz.children_recursive() {
            let a = n.accesskit_node();
            let texto = a.label().or_else(|| a.value()).unwrap_or_default();
            let sirve = match a.role() {
                Role::Label | Role::Heading | Role::Status => false,
                Role::GenericContainer | Role::Window | Role::Image => continue,
                // Dicen de qué son las que tienen adentro.
                Role::TabList | Role::ListBox => continue,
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
        self.0
            .get_by(move |n| n.label().as_deref() == Some(que) && n.role() != Role::Label)
    }

    /// Aprieta lo que dice eso y espera.
    #[track_caller]
    fn tocar(&mut self, que: &str) {
        self.boton(que).click();
        self.quieta();
    }

    fn doble_clic(&mut self, donde: Pos2) {
        self.0.event(Event::PointerMoved(donde));
        self.0.step();
        for _ in 0..2 {
            // Juntos: el arnés deja pasar un cuarto de segundo entre un cuadro y el otro.
            let apretar_y_soltar = [true, false].map(|pressed| Event::PointerButton {
                pos: donde,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            self.0.input_mut().events.extend(apretar_y_soltar);
            self.0.step();
        }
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

    /// Dónde está el diálogo abierto.
    fn dialogo(&self) -> Option<Rect> {
        self.0
            .ctx
            .memory(|m| m.top_modal_layer().and_then(|c| m.area_rect(c.id)))
    }

    /// Nada se encima con otra cosa ni queda cortado por el borde de la ventana.
    #[track_caller]
    fn todo_en_su_lugar(&mut self, donde: &str) {
        self.quieta();
        let ventana = self.0.ctx.content_rect();
        let ventana = self.dialogo().unwrap_or(ventana);
        let nodos = self.nodos();
        assert!(nodos.len() > 3, "{donde}: no hay casi nada");
        for (t, r, _) in &nodos {
            // La tira de carpetas abiertas se desplaza de costado.
            if r.bottom() <= 70.0 && r.left() < ventana.right() {
                continue;
            }
            assert!(
                r.left() >= ventana.left() - 0.5 && r.right() <= ventana.right() + 0.5,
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
    assert!(x.dice("4 archivos sueltos") && x.dice("Quedarían ordenados en 3 carpetas"));
    assert!(!hay(&d, "PDF"), "mirar no mueve nada");
    x.tocar("Ordenar 4 archivos");
    x.esperar("Listo, 4 archivos ordenados");
    assert!(hay(&d, "Imágenes/a.jpg") && hay(&d, "PDF/b.pdf"));
    // Un doble clic no aprieta lo que queda debajo del mouse.
    let boton = x.boton("Abrir Descargas").rect().center();
    x.doble_clic(boton);
    // Se abre desde otro hilo.
    let mut pedidos = 0;
    x.hasta("que se abra la carpeta", |x| {
        pedidos += x.0.state().1.sistema.tomar().len();
        pedidos > 0
    });
    x.quieta();
    assert_eq!(pedidos + x.0.state().1.sistema.tomar().len(), 1);
    x.tocar("Deshacer");
    x.esperar("4 archivos volvieron a donde estaban");
    assert!(hay(&d, "a.jpg") && !hay(&d, "PDF"));
}

/// Imágenes empieza por fecha, que es como se buscan las fotos. Por tipo ya está en orden: no
/// aparece otra Imágenes adentro, y en el inicio no se promete ordenarla.
#[test]
fn las_fotos_ya_estan_en_imagenes() {
    let mut b = Banco::nuevo();
    let d = b.carpeta(
        "Pictures",
        &["IMG-20240416-WA0001.jpg", "IMG-20240417-WA0002.jpg"],
    );
    b.conocida("Imágenes", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.esperar("¿Qué carpeta ordenamos?");
    x.0.get_by_label_contains("Imágenes, 2 archivos sueltos")
        .click();
    x.quieta();
    assert!(x.dice("Quedarían ordenados en la carpeta 2024, dentro de Imágenes."));
    assert!(x.dice("16 de abril de 2024 según su nombre"));
    x.tocar("Cómo ordenar: Por fecha");
    assert!(x.dice("Las fotos van por el día en que se sacaron."));
    x.tocar("Por tipo");
    x.esperar("Imágenes está en orden");
    assert!(x.dice("2 archivos ya están en la carpeta de su tipo."));
    x.m().cerrar_pestana(0);
    x.esperar("No hay nada para ordenar en tus carpetas de siempre.");
    assert!(!x.dice("Imágenes, 2 archivos sueltos"));
    x.tocar("Imágenes");
    x.tocar("Ver cómo quedaría por fecha");
    x.tocar("Ordenar 2 archivos");
    x.esperar("Listo, 2 archivos ordenados");
    assert!(hay(&d, "2024/04-Abril/IMG-20240416-WA0001.jpg"));
}

/// Con algo para mover, lo que ya está se cuenta con lo que se queda, y desde ahí se puede ver
/// todo por fecha.
#[test]
fn en_documentos_solo_se_mueve_lo_demas() {
    let b = Banco::nuevo();
    let d = b.carpeta("Documentos", &["a.docx", "b.docx", "c.pdf"]);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    assert!(x.dice("1 archivo para ordenar"));
    assert!(x.dice("Quedaría ordenado en la carpeta PDF, dentro de Documentos."));
    assert!(x.dice("2 que ya están en Documentos"));
    x.tocar("Cómo ordenar: Por tipo");
    x.tocar("Por tipo y año");
    x.esperar("Ordenar 3 archivos");
    assert!(x.dice("Quedarían ordenados en 2 carpetas dentro de Documentos."));
    assert!(!x.dice("Se quedan donde están"));
    x.tocar("Cómo ordenar: Por tipo y año");
    x.tocar("Por tipo");
    x.esperar("Ordenar 1 archivo");
    llegar(&mut x, "Ver cómo quedaría por fecha");
    x.tecla(Modifiers::NONE, Key::Enter);
    x.esperar("Ordenar 3 archivos");
    assert!(x.dice("Cómo ordenar: Por fecha") && x.dice("modificado el"));
    assert!(!x.dice("Ver cómo quedaría por fecha"));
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
    x.esperar("Quedarían ordenados");
    llegar(&mut x, "Ordenar 3 archivos");
    x.tecla(nada, Key::Space);
    x.esperar("Listo, 3 archivos ordenados");
    assert!(hay(&d, "Imágenes/a.jpg"));
    x.tecla(Modifiers::COMMAND, Key::Z);
    x.esperar("3 archivos volvieron");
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
    // Donde no hay buscador, el del historial.
    for s in [Seccion::Ajustes, Seccion::Copias, Seccion::Historial] {
        x.m().ir_a(s);
        x.quieta();
        x.tecla(Modifiers::COMMAND, Key::F);
        x.quieta();
        assert_eq!(x.m().seccion(), Seccion::Historial);
        assert_eq!(
            x.foco().as_deref(),
            Some("Buscar un archivo por su nombre"),
            "desde {s:?}"
        );
    }
    x.m().ir_a(Seccion::Ordenar);
    x.quieta();
    x.tecla(Modifiers::COMMAND, Key::Plus);
    assert_eq!(x.m().ajustes().letra, Letra::Grande);
    x.tecla(Modifiers::COMMAND, Key::Equals);
    x.tecla(Modifiers::COMMAND, Key::Plus);
    assert_eq!(x.m().ajustes().letra, Letra::MasGrande);
    x.tecla(Modifiers::COMMAND, Key::Num0);
    assert_eq!(x.m().ajustes().letra, Letra::Normal);
}

/// Se entra apretando lo que dice cuántos archivos fueron, y se sale volviendo.
#[test]
fn ver_que_archivos_movio_una_operacion() {
    let b = Banco::nuevo();
    let d = b.carpeta("Descargas", &["contrato.pdf", "foto.jpg"]);
    let mut x = Mesa::nueva(b, 1000.0, 700.0);
    x.m().abrir(&d);
    x.quieta();
    x.m().ordenar(false);
    x.quieta();
    x.tocar("Historial");
    x.tocar("2 archivos de Descargas");
    x.esperar("contrato.pdf");
    assert!(x.dice("foto.jpg") && x.dice("Volver al historial"));
    x.tocar("Volver al historial");
    x.esperar("¿Buscás algo que se movió?");
    assert!(!x.dice("contrato.pdf"));
    // Con Escape también se vuelve, y Ctrl+F va al buscador.
    x.tocar("2 archivos de Descargas");
    x.esperar("contrato.pdf");
    x.tecla(Modifiers::NONE, Key::Escape);
    x.esperar("¿Buscás algo que se movió?");
    x.tocar("2 archivos de Descargas");
    x.esperar("contrato.pdf");
    x.tecla(Modifiers::COMMAND, Key::F);
    x.quieta();
    assert_eq!(x.foco().as_deref(), Some("Buscar un archivo por su nombre"));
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

/// Al ordenar todas se ve el total, qué salió mal en otra y un botón que las deshace juntas.
#[test]
fn ordenar_todas_y_deshacerlas_juntas() {
    for (ancho, alto) in [(1180.0, 1000.0), (720.0, 480.0)] {
        let mut b = Banco::nuevo();
        let d = ["Descargas", "Escritorio", "Imágenes"];
        let d = d.map(|n| b.carpeta(n, &["a.jpg", "b.jpg", "c.pdf"]));
        b.conocida("Descargas", &d[0]);
        let mut x = Mesa::nueva(b, ancho, alto);
        x.m().abrir_varias(d.to_vec());
        // Las rutas se miran en otro hilo: hasta entonces no hay nada abierto.
        x.hasta("abrir las tres", |x| x.m().pestanas().len() == 3);
        x.quieta();
        x.m().mostrar(Some(0));
        x.quieta();
        fs::write(d[1].join("PDF"), "x").unwrap();
        x.tocar(if ancho < 800.0 {
            "Ordenar todas"
        } else {
            "Ordenar las 3 carpetas"
        });
        x.esperar("También se ordenaron Escritorio e Imágenes: 8 archivos en total.");
        x.esperar("En Escritorio, 1 archivo quedó sin mover");
        if ancho > 800.0 {
            x.todo_en_su_lugar("tres carpetas ordenadas");
        }
        se_recorre_con_tab(&mut x, "tres carpetas ordenadas");
        llegar(&mut x, "Ver Escritorio");
        x.tecla(Modifiers::NONE, Key::Enter);
        x.esperar("Volver a intentar");
        x.m().mostrar(Some(0));
        x.quieta();
        x.tocar("Deshacer solo esta");
        x.esperar("3 archivos volvieron a donde estaban");
        x.m().mostrar(Some(2));
        x.quieta();
        x.esperar("También se ordenó Escritorio: 5 archivos en total.");
        llegar(&mut x, "Deshacer las 2 carpetas");
        x.tecla(Modifiers::NONE, Key::Enter);
        x.esperar("5 archivos volvieron a donde estaban");
        assert!(d.iter().all(|d| hay(d, "a.jpg") && hay(d, "c.pdf")));
    }
}

/// Si la persona ya había sacado de ahí todo lo que se iba a ordenar, no hay nada en rojo ni que
/// volver a intentar.
#[test]
fn lo_que_ya_no_estaba_no_se_vuelve_a_intentar() {
    let b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.pdf"]);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    for n in ["a.jpg", "b.pdf"] {
        fs::remove_file(d.join(n)).unwrap();
    }
    x.tocar("Ordenar 2 archivos");
    x.esperar("No se movió nada");
    assert!(x.dice("2 archivos ya no estaban cuando fui a moverlos."));
    assert!(!x.dice("Volver a intentar"));
    x.todo_en_su_lugar("lo que había ya no estaba");
    x.tocar("Mirar de nuevo");
    x.esperar("d está en orden");
}

/// Dejar uno quieto para siempre no puede parecerse a borrarlo: se avisa, se encuentra buscándolo
/// y se vuelve atrás desde los dos lados.
#[test]
fn dejar_un_archivo_siempre_donde_esta() {
    for (ancho, alto) in [(1180.0, 760.0), (720.0, 480.0)] {
        let mut b = Banco::nuevo();
        let d = b.carpeta(
            "d",
            &["Contrato.pdf", "contrato de Linux.iso", "a.jpg", "b.jpg"],
        );
        b.conocida("Descargas", &d);
        let mut x = Mesa::nueva(b, ancho, alto);
        x.m().abrir(&d);
        x.quieta();
        x.m()
            .cambiar_preferencias(|p| p.no_mover = vec!["*.iso".into()]);
        x.esperar("Ordenar 3 archivos");
        if ancho < 800.0 {
            x.0.get_by_label_contains("PDF, 1 archivo").click();
            x.quieta();
        }
        let buscar = |x: &mut Mesa, que: &str| {
            x.0.get_by_label_contains("Buscar un archivo").focus();
            x.0.get_by_label_contains("Buscar un archivo")
                .type_text(que);
            x.quieta();
        };
        buscar(&mut x, "contrato");
        x.esperar("2 archivos encontrados");
        assert!(x.dice("Se queda: pediste no mover nunca los *.iso"));
        // En la ventana más chica, la lista sigue más abajo de lo que se ve.
        let entra = alto > 700.0;
        if entra {
            x.todo_en_su_lugar("uno que se queda por *.iso");
        }

        x.tocar("Más opciones para Contrato.pdf");
        x.0.get_by_label_contains("Dejarlo siempre donde está")
            .click();
        x.esperar("Contrato.pdf no se va a mover nunca");
        x.esperar("Ordenar 2 archivos");
        x.esperar("Se queda: pediste no moverlo nunca");
        assert!(x.dice("2 archivos encontrados"), "sigue estando");
        x.tocar("Deshacer");
        x.esperar("Ordenar 3 archivos");
        assert!(!x.dice("no se va a mover nunca"));

        // Con el teclado: de los que se quedan se llega al botón, y con las flechas a los demás.
        x.m().dejar_siempre("Contrato.pdf");
        x.esperar("Ordenar 2 archivos");
        x.quieta();
        se_recorre_con_tab(&mut x, "con dos que se quedan");
        let ninguna = Modifiers::NONE;
        llegar(&mut x, "Mover los *.iso: contrato de Linux.iso");
        x.tecla(ninguna, Key::ArrowDown);
        assert_eq!(x.foco().as_deref(), Some("Moverlo: Contrato.pdf"));
        x.tecla(ninguna, Key::Enter);
        x.esperar("Ordenar 3 archivos");
        x.quieta();
        // El foco no se pierde: queda en el que se acaba de volver a incluir.
        assert_eq!(x.foco().as_deref(), Some("Contrato.pdf"));
        x.tecla(ninguna, Key::ArrowDown);
        let f = x.foco();
        assert_eq!(f.as_deref(), Some("Mover los *.iso: contrato de Linux.iso"));
        x.tecla(ninguna, Key::Enter);
        x.esperar("Ordenar 4 archivos");

        // Uno que se saca por esta vez también lo dice.
        x.quieta();
        assert_eq!(x.foco().as_deref(), Some("contrato de Linux.iso"));
        x.tecla(ninguna, Key::Home);
        x.tecla(ninguna, Key::Space);
        x.esperar("Se queda por esta vez, ");
        if entra {
            x.todo_en_su_lugar("uno que se queda por esta vez");
        }
    }
}

/// También desde la lista de los que se quedan, aunque la carpeta ya no tenga nada para ordenar.
#[test]
fn volver_a_mover_uno_desde_la_lista_de_los_que_se_quedan() {
    let b = Banco::nuevo();
    let d = b.carpeta("d", &["Contrato.pdf", "a.iso", "b.iso"]);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    x.m()
        .cambiar_preferencias(|p| p.no_mover = vec!["Contrato.pdf".into(), "*.iso".into()]);
    x.esperar("está en orden");
    x.tocar("Ver cuáles");
    assert!(x.dice("Se quedan donde están"));
    x.todo_en_su_lugar("los que se quedan, sin nada para ordenar");
    x.tocar("Moverlo: Contrato.pdf");
    x.esperar("Ordenar 1 archivo");
    assert!(x.dialogo().is_none(), "ya se ve cómo quedaría");
    x.0.get_by_label_contains("Se quedan donde están").click();
    x.quieta();
    x.todo_en_su_lugar("la lista de los que se quedan");
    se_recorre_con_tab(&mut x, "la lista de los que se quedan");
    llegar(&mut x, "Mover los *.iso: a.iso");
    x.tecla(Modifiers::NONE, Key::Enter);
    x.esperar("Ordenar 3 archivos");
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

/// Lo que tiene el foco se ve entero.
#[track_caller]
fn se_ve(x: &Mesa) {
    let id = x.0.ctx.memory(|m| m.focused()).expect("nada tiene el foco");
    let r = x.0.ctx.read_response(id).unwrap();
    assert!(
        r.interact_rect.contains_rect(r.rect),
        "{:?} no se ve",
        x.foco()
    );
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

/// En una ventana baja las listas no entran: lo que se elige con las flechas se trae a la vista.
#[test]
fn lo_que_se_elige_con_las_flechas_siempre_se_ve() {
    let mut b = Banco::nuevo();
    let archivos = [
        "a.jpg", "b.pdf", "c.docx", "d.xlsx", "e.pptx", "f.mp4", "g.mp3", "h.zip", "i.exe", "j.jpg",
    ];
    let d = b.carpeta("d", &archivos);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 480.0);
    x.m().abrir(&d);
    x.quieta();
    llegar(&mut x, "Imágenes");
    x.tecla(Modifiers::NONE, Key::End);
    se_ve(&x);

    x.tecla(Modifiers::NONE, Key::Home);
    se_ve(&x);
    x.tocar("Más opciones para a.jpg");
    x.0.get_by_label_contains("Mandar a otra carpeta").click();
    x.quieta();
    x.tecla(Modifiers::NONE, Key::End);
    se_ve(&x);
}

/// Los anchos en que se revisa cada pantalla. Con la letra más grande entra menos: agrandarla es
/// lo mismo que achicar la ventana.
fn anchos(letra: Letra) -> [f32; 5] {
    [720.0, 860.0, 1000.0, 1180.0, 1600.0].map(|a| (a / letra.escala()).floor())
}

/// Las pantallas en ventanas de distinto ancho: nada se encima ni se corta.
#[track_caller]
fn revisar_lugares(letra: Letra) {
    for ancho in anchos(letra) {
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

/// En la ventana más chica y con la letra más grande, lo que se desplaza termina antes de los
/// botones de abajo.
#[test]
fn el_resultado_no_tapa_los_botones() {
    let b = Banco::nuevo();
    let d = b.carpeta("Descargas", &["a.jpg", "b.pdf", "c.mp3", "d.zip"]);
    let e = Letra::MasGrande.escala();
    let mut x = Mesa::nueva(b, (720.0 / e).floor(), (480.0 / e).floor());
    x.m().cambiar_ajustes(|a| a.letra = Letra::MasGrande);
    x.m().abrir(&d);
    x.quieta();
    x.m().ordenar(false);
    x.quieta();
    x.esperar("Listo, 4 archivos ordenados");
    assert!(x.dice("Que no se vuelva a desordenar"));
    let barra = x.boton("Barra de desplazamiento").rect();
    let abrir = x.boton("Abrir Descargas").rect();
    assert!(barra.bottom() <= abrir.top(), "{barra:?} {abrir:?}");
}

/// Ofrecer una regla no puede tapar los archivos: si no hay lugar, no se ofrece.
#[test]
fn ofrecer_una_regla_no_tapa_los_archivos() {
    for (letra, se_ofrece) in [
        (Letra::Normal, true),
        (Letra::Grande, false),
        (Letra::MasGrande, false),
    ] {
        let b = Banco::nuevo();
        let d = b.carpeta("Descargas", &["a.pdf", "b.pdf", "c.jpg"]);
        let e = letra.escala();
        let mut x = Mesa::nueva(b, (720.0 / e).floor(), (480.0 / e).floor());
        x.m().cambiar_ajustes(|a| a.letra = letra);
        x.m().abrir(&d);
        x.quieta();
        x.0.get_by_label_contains("PDF, 2 archivos").click();
        x.quieta();
        let programas = "Programas e instaladores";
        x.m().elegir_destino(0, Some(programas)).unwrap();
        x.quieta();
        assert_eq!(x.dice("Siempre así"), se_ofrece, "{letra:?}");
        let pie = x.0.get_by_label("Ordenar 3 archivos").rect();
        let buscar = x.boton("Buscar un archivo").rect();
        assert!(buscar.bottom() < pie.top(), "{letra:?}: {buscar:?} {pie:?}");
    }
}

/// Escribir una regla va diciendo qué falta y qué va a pasar; al volver, la carpeta abierta ya la
/// tiene en cuenta; y se puede cambiar sin hacerla de nuevo.
#[test]
fn una_regla_se_hace_y_se_cambia() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.xml", "b.xml", "c.pdf"]);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.m().ir_a(Seccion::Ajustes);
    x.quieta();
    x.tocar("Agregar regla");
    assert_eq!(x.foco().as_deref(), Some("Los que terminan en"));
    let guardar = |x: &Mesa| !x.boton("Guardar la regla").accesskit_node().is_disabled();
    assert!(!guardar(&x) && x.dice("Falta decir cuáles") && x.dice("Falta el nombre"));
    x.boton("Los que terminan en").type_text("xml");
    x.esperar("Entran los que terminen en .xml.");
    assert!(!guardar(&x) && !x.dice("Falta decir cuáles") && x.dice("Falta el nombre"));
    x.boton("Nombre de la carpeta").focus();
    x.boton("Nombre de la carpeta").type_text("Mis facturas");
    x.esperar("Se crea dentro de la carpeta que ordenes. Por ejemplo, Descargas › Mis facturas.");
    assert!(guardar(&x) && !x.dice("Falta"));
    // Lo mismo dice el lector de pantalla al llegar al campo.
    let nombre = x.boton("Nombre de la carpeta");
    let nota = nombre.accesskit_node().description().unwrap_or_default();
    assert!(nota.contains("Descargas › Mis facturas"), "{nota}");
    x.tecla(Modifiers::NONE, Key::Enter);
    assert!(x.dialogo().is_none());
    x.m().ir_a(Seccion::Ordenar);
    x.quieta();
    x.esperar("Mis facturas");

    // Otra más, para ver que la primera no cambia de lugar.
    let zip = Regla {
        extension: Some(".zip".into()),
        contiene: None,
        accion: Accion::NoMover,
    };
    x.m().cambiar_ajustes(|a| a.agregar_regla(zip.clone()));
    x.m().ir_a(Seccion::Ajustes);
    x.quieta();
    // Tocar la frase es lo mismo que «Cambiar».
    x.0.get_by_label("Los .xml van a Mis facturas").click();
    x.quieta();
    assert!(x.dice("Cambiar la regla"));
    let nodo = |x: &Mesa, n: &str| x.boton(n).accesskit_node().value();
    assert_eq!(nodo(&x, "Los que terminan en").as_deref(), Some(".xml"));
    assert_eq!(
        nodo(&x, "Nombre de la carpeta").as_deref(),
        Some("Mis facturas")
    );
    assert!(!x.dice("Ya tenés una regla"), "es la misma");
    x.tecla(Modifiers::NONE, Key::Escape);
    x.tocar("Cambiar la regla: Los .xml van a Mis facturas");
    x.boton("Los que tienen en el nombre").focus();
    x.boton("Los que tienen en el nombre").type_text("a");
    x.esperar("Entran los que terminen en .xml y además tengan «a» en el nombre.");
    x.tocar("Guardar la regla");
    let r = &x.m().ajustes().reglas;
    assert_eq!((r.len(), r[0].contiene.as_deref()), (2, Some("a")));
    assert_eq!(r[1], zip);
    // Si queda igual que otra, avisa antes.
    x.tocar("Agregar regla");
    x.boton("Los que terminan en").type_text(".zip");
    x.esperar("Ya tenés una regla para esos (no se mueven): esta la reemplaza.");
    // Una terminación que no existe se dice al lado del campo.
    let al_lado = |x: &Mesa, n: &str| x.boton(n).rect().x_range();
    let antes = al_lado(&x, "Los que tienen en el nombre");
    x.boton("Los que terminan en").type_text(", .rar");
    x.esperar("Va una sola terminación");
    assert!(!guardar(&x));
    // Un error largo no corre lo que está al lado.
    assert_eq!(al_lado(&x, "Los que tienen en el nombre"), antes);
    let antes = al_lado(&x, "Usar una de las de siempre");
    x.boton("Nombre de la carpeta").focus();
    x.boton("Nombre de la carpeta").type_text("C:");
    x.esperar("Escribí solo el nombre: la carpeta se crea dentro de la que ordenás.");
    assert_eq!(al_lado(&x, "Usar una de las de siempre"), antes);
}

/// Con varias carpetas en una ventana angosta, agregar otra sigue a mano.
#[test]
fn agregar_una_carpeta_siempre_se_ve() {
    for ancho in [720.0, 1180.0] {
        let b = Banco::nuevo();
        let nombres = ["Descargas", "Escritorio", "Documentos", "Imágenes"];
        let d = nombres.map(|n| b.carpeta(n, &["a.jpg"]));
        let mut x = Mesa::nueva(b, ancho, 480.0);
        x.m().abrir_varias(d.to_vec());
        x.hasta("abrir las cuatro", |x| x.m().pestanas().len() == 4);
        x.quieta();
        for (i, n) in nombres.iter().enumerate() {
            x.m().mostrar(Some(i));
            x.quieta();
            let r = x.boton("Agregar carpeta").rect();
            assert!(r.right() <= ancho && r.left() >= 0.0, "{ancho}: {r:?}");
            let suya = format!("{n}, 1");
            let suya = x.boton(&suya).rect();
            assert!(suya.right() <= r.left(), "{ancho}: {suya:?} {r:?}");
        }
        x.boton("Agregar carpeta").click();
        x.quieta();
        assert_eq!(x.m().actual(), None);
        let r = x.boton("Agregar carpeta").rect();
        assert!(r.right() <= ancho && r.left() >= 0.0, "{ancho}: {r:?}");
    }
}

/// Escape borra lo que se buscaba y deja seguir escribiendo; otra vez, sale del buscador.
#[test]
fn escape_borra_lo_que_se_buscaba() {
    let b = Banco::nuevo();
    let d = b.carpeta("d", &["Contrato.pdf", "a.jpg"]);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.quieta();
    x.tecla(Modifiers::COMMAND, Key::F);
    x.boton("Buscar un archivo").type_text("contrato");
    x.esperar("1 archivo encontrado");
    x.tecla(Modifiers::NONE, Key::Escape);
    assert!(!x.dice("encontrado"));
    x.boton("Buscar un archivo").type_text("jpg");
    x.esperar("1 archivo encontrado");
    for se_escribe in [true, false] {
        x.tecla(Modifiers::NONE, Key::Escape);
        let buscador = x.foco().is_some_and(|f| f.contains("Buscar un archivo"));
        assert_eq!((x.dice("encontrado"), buscador), (false, se_escribe));
    }
}

/// Lo que se ordenó junto se puede deshacer junto aunque ya no esté la pantalla del resultado.
#[test]
fn desde_el_historial_se_deshacen_juntas() {
    let b = Banco::nuevo();
    let d = ["Descargas", "Escritorio", "Fotos"].map(|n| b.carpeta(n, &["a.jpg", "b.pdf"]));
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d[2]);
    x.quieta();
    x.tocar("Ordenar 2 archivos");
    x.esperar("Listo, 2 archivos");
    x.m().cerrar_pestana(0);
    x.m().abrir_varias(d[..2].to_vec());
    x.hasta("abrir las dos", |x| x.m().pestanas().len() == 2);
    x.quieta();
    x.tocar("Ordenar las 2 carpetas");
    x.esperar("Listo, ");
    x.m().ir_a(Seccion::Historial);
    x.quieta();
    // La que se ordenó sola no tiene con quién.
    x.tocar("Más opciones para 2 archivos de Fotos");
    x.esperar("Abrir la carpeta");
    assert!(!x.dice("que se hicieron juntas"));
    x.tecla(Modifiers::NONE, Key::Escape);
    x.tocar("Más opciones para 2 archivos de Escritorio");
    x.tocar("Deshacer las 2 que se hicieron juntas");
    x.esperar("4 archivos volvieron a donde estaban");
    assert!(d[..2].iter().all(|d| hay(d, "a.jpg") && hay(d, "b.pdf")));
    assert!(hay(&d[2], "Imágenes/a.jpg"));
}

/// Una regla que manda a Documentos, en Documentos no arma otra adentro: el ejemplo es con otra.
#[test]
fn el_ejemplo_de_una_regla_es_cierto() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.xml"]);
    b.conocida("Documentos", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().abrir(&d);
    x.m().ir_a(Seccion::Ajustes);
    x.quieta();
    x.tocar("Agregar regla");
    x.boton("Nombre de la carpeta").focus();
    x.boton("Nombre de la carpeta")
        .type_text("documentos / Casa");
    x.esperar("Por ejemplo, Descargas › documentos › Casa.");
}

/// De cada copia se lee en qué carpeta está, aunque la ventana sea angosta y las rutas largas, y
/// de la que se queda, por qué.
#[test]
fn se_sabe_cual_es_cada_copia() {
    for (ancho, alto) in [(554.0, 1200.0), (720.0, 1200.0), (1180.0, 760.0)] {
        let mut b = Banco::nuevo();
        let largo = "Capturas de pantalla de las reuniones del segundo semestre";
        let propia = format!("Documentos/{largo}/Para la presentación/a.png");
        let d = b.carpeta(
            "Descargas",
            &[
                &*propia,
                "a.png",
                "Fotos del viaje/a (1).png",
                "Fotos del viaje/sola.png",
            ],
        );
        for otra in ["a.png", "Fotos del viaje/a (1).png"] {
            fs::copy(d.join(&propia), d.join(otra)).unwrap();
        }
        b.conocida("Descargas", &d);
        let mut x = Mesa::nueva(b, ancho, alto);
        x.m().ir_a(Seccion::Copias);
        x.m().buscar_copias();
        x.hasta("encontrarlas", |x| x.m().copias().resultado().is_some());
        let donde = format!("{ancho} × {alto}");
        x.todo_en_su_lugar(&donde);
        let se_leen = |x: &Mesa, carpetas: &[&str]| {
            for c in carpetas {
                assert!(x.dice(c), "{donde}: falta «{c}»: {:#?}", x.todo());
            }
        };
        let propia = format!("Descargas › Documentos › {largo} › Para la presentación");
        se_leen(
            &x,
            &[&propia, "Descargas › Fotos del viaje", "3 iguales de"],
        );
        // El nombre, solo si no es el que encabeza el grupo.
        let veces = |x: &Mesa, que: &str| {
            let renglon = |t: &&String| *t == que || t.starts_with(&format!("{que}, "));
            x.todo().iter().filter(renglon).count()
        };
        assert_eq!((veces(&x, "a.png"), veces(&x, "a (1).png")), (1, 1));
        let por_que = |x: &Mesa, que: &str| x.todo().iter().any(|t| t.ends_with(que));
        assert!(por_que(&x, "stá en una carpeta tuya") && !por_que(&x, "a elegiste vos"));
        // Se elige tocando la carpeta, no solo el redondel.
        x.0.get_by_label("Descargas").click();
        x.quieta();
        assert_eq!(x.m().copias().resultado().unwrap().se_queda, [2]);
        assert!(!por_que(&x, "stá en una carpeta tuya") && por_que(&x, "a elegiste vos"));
        x.todo_en_su_lugar(&donde);
    }
}

/// Una casa con de todo: carpetas que se cuidan solas, reglas, archivos repetidos e historial.
fn casa_llena() -> (Banco, PathBuf) {
    let mut b = Banco::nuevo();
    let largo = "un nombre que no entra en ningún renglón de la ventana aunque se la agrande \
                 todo lo que da la pantalla más ancha.pdf";
    let d = b.carpeta(
        "Descargas de la computadora del comedor",
        &["a.jpg", largo, "c.xml", "acceso.lnk", "e.mp3", "f.zip"],
    );
    let otra = b.carpeta("Escritorio", &["x.jpg", "y.pdf", "Viaje/z.jpg"]);
    fs::copy(d.join(largo), otra.join("Viaje/el mismo.pdf")).unwrap();
    fs::copy(d.join("a.jpg"), otra.join("Viaje/a (1).jpg")).unwrap();
    fs::copy(d.join("a.jpg"), otra.join("a (2).jpg")).unwrap();
    b.conocida("Descargas", &d);
    b.conocida("Escritorio", &otra);
    // Algo que ya se ordenó solo, de una carpeta con el nombre bien largo.
    let sola = b.carpeta(
        "La carpeta donde el escáner deja todo lo que se escanea",
        &["1.pdf", "2.pdf", "3.jpg"],
    );
    let plan = planificar(&sola, Modo::Tipo, &Opciones::default()).unwrap();
    controlador::aplicar_planes(&[plan], TipoOperacion::Automatico, None);
    b.arrancar();
    for r in [
        Regla {
            extension: Some(".xml".into()),
            contiene: None,
            accion: Accion::Carpeta("Casa/Facturas".into()),
        },
        Regla {
            extension: Some(".blend".into()),
            contiene: Some("trabajo práctico de la facultad".into()),
            accion: Accion::NoMover,
        },
    ] {
        b.m().cambiar_ajustes(|a| a.reglas.push(r));
    }
    b.m().mantener_ordenada(&d);
    b.m()
        .cambiar_automatico(&otra, |v| v.cuidado = Cuidado::Avisar);
    b.m().mantener_ordenada(&sola);
    b.hasta("que se sepa cómo está cada una", |m| {
        m.automatico().situaciones.len() == 3
    });
    b.apagar();
    (b, d)
}

/// Pasa por todas las pantallas con algo adentro.
#[track_caller]
fn recorrer(x: &mut Mesa, d: &Path, mut ver: impl FnMut(&mut Mesa, &str)) {
    x.quieta();
    ver(x, "inicio");
    x.m().abrir(d);
    ver(x, "una carpeta");
    x.m().ordenar(false);
    ver(x, "el resultado");
    x.m().ir_a(Seccion::Automatico);
    ver(x, "automático");
    x.m().ir_a(Seccion::Copias);
    ver(x, "dónde buscar copias");
    x.m().buscar_copias();
    x.hasta("encontrarlas", |x| x.m().copias().resultado().is_some());
    ver(x, "las copias");
    x.m().apartar_copias();
    x.hasta("apartarlas", |x| x.m().copias().ocupan().0 > 0);
    ver(x, "las copias apartadas");
    x.m().copias_mut().volver();
    ver(x, "dónde buscar, con copias apartadas");
    x.m().ir_a(Seccion::Historial);
    ver(x, "el historial");
    let id = x.m().historial().filas.as_ref().unwrap()[0].id.clone();
    x.m().ver_operacion(&id);
    x.hasta("ver qué movió", |x| {
        let v = x.m().historial().viendo.as_ref();
        v.is_some_and(|v| v.archivos.is_some())
    });
    ver(x, "los archivos de una operación");
    x.m().ir_a(Seccion::Ajustes);
    ver(x, "los ajustes");
}

#[track_caller]
fn revisar_lugares_con_todo(letra: Letra) {
    for ancho in anchos(letra) {
        let (b, d) = casa_llena();
        let mut x = Mesa::nueva(b, ancho, 2400.0);
        x.m().cambiar_ajustes(|a| a.letra = letra);
        recorrer(&mut x, &d, |x, que| {
            x.todo_en_su_lugar(&format!("{que}, {ancho} de ancho, letra {letra:?}"));
        });
    }
}

#[test]
fn nada_se_encima_con_todo_activado() {
    revisar_lugares_con_todo(Letra::Normal);
}

#[test]
fn nada_se_encima_con_todo_activado_y_letra_mas_grande() {
    revisar_lugares_con_todo(Letra::MasGrande);
}

#[test]
fn con_tab_se_llega_a_todo_con_todo_activado() {
    let (b, d) = casa_llena();
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    recorrer(&mut x, &d, se_recorre_con_tab);
}

/// Lo que ve un lector de pantalla: todo lo que nombra tiene un lugar en la ventana, y lo que
/// se usa tiene nombre.
#[track_caller]
fn se_puede_leer(x: &Mesa, donde: &str) {
    for n in x.0.root().children_recursive() {
        let a = n.accesskit_node();
        let rol = a.role();
        // Lo que no se nombra: lo que solo contiene a otros y los pedazos de lo que se escribe.
        let mudos = [Role::GenericContainer, Role::Window, Role::TextRun];
        if mudos.contains(&rol) || a.is_hidden() {
            continue;
        }
        let nombre = a.label().or_else(|| a.value()).unwrap_or_default();
        let lugar = a.raw_bounds();
        assert!(
            lugar.is_some_and(|r| [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite())),
            "{donde}: {rol:?} «{nombre}» no dice dónde está: {lugar:?}"
        );
        assert!(!nombre.is_empty(), "{donde}: {rol:?} sin nombre: {lugar:?}");
    }
}

#[test]
fn un_lector_de_pantalla_sabe_que_es_cada_cosa() {
    let (b, d) = casa_llena();
    let mut x = Mesa::nueva(b, 1180.0, 480.0);
    recorrer(&mut x, &d, |x, donde| {
        x.quieta();
        se_puede_leer(x, donde);
    });
    // Las reglas y las opciones no entran en la ventana: ahí está la barra.
    assert!(x.dice("Barra de desplazamiento"));

    // De las pestañas y las carpetas una está elegida: no son botones que se prenden y apagan.
    let elegida = |x: &Mesa, que: &str| {
        let n = x.0.get_by(|n| {
            matches!(n.role(), Role::Tab | Role::ListBoxOption)
                && n.label().is_some_and(|t| t.starts_with(que))
        });
        let a = n.accesskit_node();
        assert_eq!(a.toggled(), None, "{que}");
        a.is_selected()
    };
    let d = x.0.state().1.carpeta("otra", &["a.jpg", "b.pdf", "c.mp3"]);
    x.m().ir_a(Seccion::Ordenar);
    x.m().abrir(&d);
    x.quieta();
    for (que, si) in [
        ("Ordenar", true),
        ("Automático", false),
        ("Ajustes", false),
        ("otra, 3", true),
        ("Descargas", false),
        ("Imágenes, 1 archivo", true),
        ("Música, 1 archivo", false),
    ] {
        assert_eq!(elegida(&x, que), Some(si), "{que}");
    }
}

/// En la ventana más chica se ven enteras todas las partes del programa: con la letra más
/// grande, si no se llega a Ajustes no hay cómo volver a achicarla.
#[test]
fn el_riel_entra_en_la_ventana_mas_chica() {
    for letra in [Letra::Normal, Letra::Grande, Letra::MasGrande] {
        let (b, _) = casa_llena();
        let mut x = Mesa::nueva(b, 720.0, 480.0);
        x.m().cambiar_ajustes(|a| a.letra = letra);
        x.quieta();
        let ventana = x.0.ctx.content_rect();
        let mut hasta = 0.0;
        for que in ["Ordenar", "Automático", "Copias", "Historial", "Ajustes"] {
            let r = x.boton(que).rect();
            assert!(ventana.contains_rect(r), "{que} no entra: {r:?}, {letra:?}");
            assert!(r.top() >= hasta, "{que} se encima: {r:?}, {letra:?}");
            hasta = r.bottom();
        }
    }
}

/// Al abrir una carpeta en la ventana más chica se llega a ver algún archivo entero, y desde
/// ahí se vuelve.
#[test]
fn en_la_ventana_mas_chica_se_ven_los_archivos() {
    for letra in [Letra::Normal, Letra::Grande, Letra::MasGrande] {
        let b = Banco::nuevo();
        let d = b.carpeta("Downloads", &["a.jpg", "b.jpg", "c.mp3"]);
        let mut x = Mesa::nueva(b, 720.0, 480.0);
        x.m().cambiar_ajustes(|a| a.letra = letra);
        x.m().abrir_varias(vec![d]);
        x.esperar("3 archivos sueltos");
        x.0.get_by_label_contains("Imágenes, 2 archivos").click();
        x.quieta();
        let archivo = x
            .nodos()
            .into_iter()
            .find(|n| n.0.starts_with("a.jpg"))
            .unwrap()
            .1;
        let boton = x.boton("Ordenar 3 archivos").rect();
        assert!(
            archivo.bottom() < boton.top(),
            "{archivo:?} queda tapado por {boton:?}, {letra:?}"
        );
        x.todo_en_su_lugar(&format!("la lista angosta, {letra:?}"));
        x.tocar("Volver a las carpetas");
        assert!(x.dice("Música, 1 archivo"), "{letra:?}");
    }
}

/// Los diálogos entran en la ventana más chica, y donde hay lugar para verlos enteros no se
/// encima nada.
#[test]
fn los_dialogos_entran() {
    for (letra, ancho, alto) in [
        (Letra::Normal, 1180.0, 1000.0),
        (Letra::MasGrande, 720.0, 1300.0),
        (Letra::Normal, 720.0, 480.0),
        (Letra::MasGrande, 720.0, 480.0),
        // La ventana más chica con la letra más grande, en puntos.
        (Letra::MasGrande, 554.0, 369.0),
    ] {
        let (b, d) = casa_llena();
        let mut x = Mesa::nueva(b, ancho, alto);
        x.m().cambiar_ajustes(|a| a.letra = letra);
        let revisar = |x: &mut Mesa, que: &str| {
            let donde = format!("{que}, {ancho} × {alto}, letra {letra:?}");
            x.hasta(&donde, |x| x.dialogo().is_some());
            if alto > 480.0 {
                x.todo_en_su_lugar(&donde);
            }
            x.quieta();
            let (d, ventana) = (x.dialogo().unwrap(), x.0.ctx.content_rect());
            assert!(ventana.contains_rect(d), "{donde}: {d:?} no entra");
            se_puede_leer(x, &donde);
            x.tecla(Modifiers::NONE, Key::Escape);
            assert!(x.dialogo().is_none(), "{donde}: Escape no lo cierra");
        };
        x.m().ir_a(Seccion::Ajustes);
        x.quieta();
        x.boton("Agregar regla").click_accesskit();
        revisar(&mut x, "una regla");
        x.m().abrir(&d);
        x.quieta();
        x.tocar("Cómo ordenar: Por tipo");
        x.0.get_by_label_contains("Más opciones para esta carpeta")
            .click();
        revisar(&mut x, "las opciones");
        x.m().ordenar(false);
        x.quieta();
        x.m().ir_a(Seccion::Copias);
        x.m().buscar_copias();
        x.hasta("encontrarlas", |x| x.m().copias().resultado().is_some());
        x.m().apartar_copias();
        x.hasta("apartarlas", |x| x.m().copias().ocupan().0 > 0);
        x.quieta();
        x.boton("Mandar a la Papelera").click_accesskit();
        revisar(&mut x, "las copias apartadas");
        x.m().ir_a(Seccion::Historial);
        x.m().preguntar(Dialogo::OlvidarTodo);
        revisar(&mut x, "vaciar el historial");
        x.m().preguntar(Dialogo::Cerrar);
        revisar(&mut x, "cerrar");
    }
}

/// Está en dos pantallas y es lo mismo: se cambia en una y se ve en la otra.
#[test]
fn arrancar_al_iniciar_windows_se_encuentra_en_los_dos_lados() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Downloads", &["a.jpg", "b.pdf"]);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 1000.0);
    let que = "Arrancar al iniciar Windows";
    x.m().ir_a(Seccion::Automatico);
    x.quieta();
    assert!(!x.dice(que), "sin ninguna carpeta no viene al caso");
    x.m().ir_a(Seccion::Ajustes);
    x.esperar("Solo arranca si hay alguna carpeta en automático. Ahora no hay ninguna.");
    x.m().mantener_ordenada(&d);
    x.esperar("Así se cuida Descargas desde que prendés la computadora");
    // La descripción y si está prendido, en cada una.
    let como_esta = |x: &Mesa| {
        let y = x.boton(que).rect().center().y;
        let cerca = |r: Rect| (r.center().y - y).abs() < 40.0;
        let textos = x
            .nodos()
            .into_iter()
            .filter(|(t, r, _)| cerca(*r) && t.contains("computadora"));
        let textos: Vec<String> = textos.map(|n| n.0).collect();
        let prendido = x.boton(que).accesskit_node().toggled();
        (textos, format!("{prendido:?}"))
    };
    let en_ajustes = como_esta(&x);
    assert_eq!(en_ajustes.0.len(), 1);
    x.m().ir_a(Seccion::Automatico);
    x.quieta();
    assert_eq!(como_esta(&x), en_ajustes);
    x.tocar(que);
    x.esperar("La próxima vez que prendas la computadora no se cuida Descargas");
    let apagado = como_esta(&x);
    assert_ne!(apagado.1, en_ajustes.1);
    x.m().ir_a(Seccion::Ajustes);
    x.quieta();
    assert_eq!(como_esta(&x), apagado);
}

/// Lo que se lee de una carpeta en automático, y desde ahí se la ordena sin esperar.
#[test]
fn con_muchos_sueltos_se_pueden_ordenar_ahora() {
    let mut b = Banco::nuevo();
    let nombres: Vec<String> = (0..205).map(|i| format!("{i}.jpg")).collect();
    let nombres: Vec<&str> = nombres.iter().map(String::as_str).collect();
    let d = b.carpeta("Downloads", &nombres);
    b.conocida("Descargas", &d);
    let mut x = Mesa::nueva(b, 1180.0, 760.0);
    x.m().ir_a(Seccion::Automatico);
    x.quieta();
    assert!(x.dice("Espero un día antes de mover cada archivo"));
    x.tocar("Poner Descargas en automático");
    x.esperar("Hay 205 archivos sueltos. Son muchos: mañana a la");
    assert!(x.dice("te voy a preguntar antes de moverlos"));
    x.tocar("Ver cómo quedaría");
    x.tocar("Ordenar 205 archivos");
    x.esperar("Listo, 205 archivos ordenados");
    assert!(x.dice("Descargas está en automático"));
}

/// Las otras cosas que puede decir la pantalla: nada se encima ni se corta.
#[test]
fn el_automatico_cuando_algo_no_anda() {
    // La segunda es la ventana más chica con la letra más grande.
    for ancho in [1180.0, 720.0 / Letra::MasGrande.escala()] {
        let (b, d) = casa_llena();
        let juego = b.carpeta("Juego", &["juego.exe", "motor.dll", "leeme.txt"]);
        let muchas: Vec<String> = (0..205).map(|i| format!("{i}.jpg")).collect();
        let muchas: Vec<&str> = muchas.iter().map(String::as_str).collect();
        let fotos = b.carpeta("Fotos", &muchas);
        let datos = d.with_file_name("datos");
        let mut x = Mesa::nueva(b, ancho, 2400.0);
        x.m().mantener_ordenada(&juego);
        x.m().ir_a(Seccion::Automatico);
        x.esperar("Juego no se está cuidando");
        x.todo_en_su_lugar("una que no se puede");
        x.m()
            .cambiar_automatico(&fotos, |v| v.espera = Espera::AlMomento);
        x.esperar("Son muchos: en unos minutos te voy a preguntar antes de moverlos");
        x.todo_en_su_lugar("por preguntar");
        // La parte que las cuida ya las vio hace un minuto, y ahora le toca preguntar.
        let mut v = Vigilante::abrir().unwrap();
        for hace in [60, 0] {
            let hora = SystemTime::now() - Duration::from_secs(hace);
            v.revisar(&Configuracion::cargar(), hora, &|_| Default::default());
        }
        x.m().actualizar();
        x.esperar("Hay 205 archivos para ordenar en Fotos");
        x.todo_en_su_lugar("la pregunta");
        x.m().pausar(Some(chrono::Utc::now().timestamp() + 3600));
        x.esperar("Mientras esté en pausa se quedan ahí");
        assert!(!x.dice("Se ordenan") && !x.dice("El primero se ordena"));
        x.todo_en_su_lugar("en pausa");
        x.m().pausar(None);
        x.quieta();

        let lista = datos.join("automatico.json");
        fs::remove_file(&lista).unwrap();
        fs::create_dir(&lista).unwrap();
        x.m().actualizar();
        x.esperar("Ahora no se puede leer qué carpetas están en automático");
        assert!(x.dice("Juego no se está cuidando"), "sigue lo que se sabía");
        x.todo_en_su_lugar("sin poder leer la lista");
        fs::remove_dir(&lista).unwrap();
        fs::write(&lista, "{ roto").unwrap();
        x.m().actualizar();
        x.esperar("Hay que volver a elegir las carpetas en automático");
        x.todo_en_su_lugar("con la lista dañada");
        fs::create_dir(&lista).unwrap();
        x.m().actualizar();
        x.esperar("Ahora no se puede leer qué carpetas están en automático");
        assert!(!x.dice("Prendé la que quieras") && !x.dice("Agregar carpeta"));
        x.todo_en_su_lugar("sin saber qué se cuida");
        fs::remove_dir(&lista).unwrap();
        x.m().actualizar();
        x.esperar("Hay que volver a elegir las carpetas en automático");
        x.tocar("Cerrar el aviso");
        x.hasta("que se vaya", |x| x.m().automatico().danada.is_none());
        x.quieta();
        assert!(lista.is_file());
    }
}
