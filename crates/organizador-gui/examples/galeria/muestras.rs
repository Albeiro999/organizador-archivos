//! Cada familia de componentes en todos sus estados.

use super::*;
use organizador_core::categorias::{nombres_de_categorias, COPIAS};

/// Un renglón de la muestra: qué es, a la izquierda, y los ejemplos.
fn muestra(ui: &mut Ui, que: &str, f: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(130.0, 30.0), Sense::hover());
        en(ui, rect, Layout::left_to_right(Align::Center), |ui| {
            ui.add(Texto::nuevo(que).letra(Letra::Chica).suave());
        });
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 12.0);
                f(ui);
            });
        });
    });
    ui.add_space(16.0);
}

impl Galeria {
    /// La hoja donde van las muestras.
    pub fn muestrario(&mut self, ui: &mut Ui, ventana: Rect, que: &str) {
        let hoja = ventana.shrink(16.0);
        ui.painter().rect_filled(hoja, 16, Tema::de(ui).hoja);
        en(ui, hoja.shrink2(vec2(28.0, 24.0)), abajo(), |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| match que {
                    "letras" => letras(ui),
                    "colores" => colores(ui),
                    "iconos" => todos_los_iconos(ui),
                    "botones" => self.botones(ui),
                    "controles" => self.controles(ui),
                    "campos" => self.campos(ui),
                    "avisos" => avisos(ui),
                    "archivos" => self.archivos(ui),
                    "mosaico" => self.mosaicos(ui),
                    _ => self.preguntar(ui),
                });
        });
    }

    fn botones(&mut self, ui: &mut Ui) {
        muestra(ui, "Principal", |ui| {
            ui.add(BotonPrincipal::nuevo("Ordenar 1.210 archivos"));
            ui.add(BotonPrincipal::nuevo("Abrir Descargas").icono(Icono::Abrir));
            ui.add_enabled(false, BotonPrincipal::nuevo("Ordenar"));
        });
        muestra(ui, "Ocupado", |ui| {
            ui.add(BotonPrincipal::nuevo("Ordenando").ocupado(true));
            ui.add(BotonPrincipal::nuevo("Revisando").mediano().ocupado(true));
        });
        muestra(ui, "Mediano", |ui| {
            ui.add(BotonPrincipal::nuevo("Mantener Descargas ordenada").mediano());
            let otro = BotonPrincipal::nuevo("Mantener").mediano();
            ui.add_enabled(false, otro);
        });
        muestra(ui, "Común", |ui| {
            ui.add(Boton::nuevo("Deshacer").icono(Icono::Deshacer));
            ui.add(Boton::nuevo("Agregar carpeta").icono(Icono::Mas));
            ui.add(Boton::nuevo("Cancelar"));
            ui.add_enabled(false, Boton::nuevo("Deshacer").icono(Icono::Deshacer));
        });
        muestra(ui, "Chico", |ui| {
            ui.add(Boton::nuevo("Mostrar").chico());
            ui.add(Boton::nuevo("Deshacer").icono(Icono::Deshacer).chico());
        });
        muestra(ui, "Con menú", |ui| {
            Desplegable::nuevo("Por tipo").mostrar(ui, menu_de_archivo);
            let cada = [(0, "Después de 1 día"), (1, "Una vez por semana")];
            Desplegable::nuevo(cada[self.cada[0]].1)
                .nombre("Cuándo")
                .elegir(ui, &mut self.cada[0], &cada);
            ui.add_enabled_ui(false, |ui| {
                Desplegable::nuevo("Por fecha").mostrar(ui, |_| {});
            });
        });
        muestra(ui, "Solo ícono", |ui| {
            ui.add(BotonIcono::nuevo(Icono::Ajustes, "Ajustes"));
            ui.add(BotonIcono::nuevo(Icono::Papelera, "Mandar a la papelera"));
            ui.add(BotonIcono::nuevo(Icono::Cerrar, "Cerrar").suave());
            let mas = ui.add(BotonIcono::nuevo(Icono::Opciones, "Más opciones").chico());
            menu(&mas, menu_de_archivo);
            ui.add_enabled(false, BotonIcono::nuevo(Icono::Editar, "Cambiar el nombre"));
        });
        muestra(ui, "Enlaces", |ui| {
            ui.add(Enlace::nuevo("Ver cuáles"));
            ui.add(Enlace::nuevo("Quitar").suave());
            ui.add_enabled(false, Enlace::nuevo("Ver cuáles"));
        });
        muestra(ui, "Pestañas", |ui| {
            let t = Tema::de(ui);
            let tira = egui::Frame::new().fill(t.mesa).corner_radius(10);
            tira.show(ui, |ui| {
                ui.set_width(860.0);
                let fila = Layout::left_to_right(Align::Max);
                ui.allocate_ui_with_layout(vec2(860.0, 52.0), fila, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(10.0);
                    let nombres = [
                        ("Descargas", "1.210"),
                        ("Escritorio", "38"),
                        (
                            "Fotos del casamiento de Martín y Julia en Bariloche",
                            "2.114",
                        ),
                    ];
                    for (i, (nombre, cantidad)) in nombres.into_iter().enumerate() {
                        let p = Pestana::nueva(nombre, self.pestana == i)
                            .cantidad(cantidad)
                            .cerrable();
                        if p.mostrar(ui).clicked() {
                            self.pestana = i;
                        }
                    }
                    ui.add(Pestana::agregar("Agregar carpeta"));
                });
            });
        });
    }

    fn controles(&mut self, ui: &mut Ui) {
        muestra(ui, "Segmentos", |ui| {
            ui.add(Segmentos::nuevo(
                "Qué se muestra",
                &mut self.ordenada,
                &[(false, "Ahora"), (true, "Ordenada")],
            ));
            ui.add(Segmentos::nuevo(
                "Colores",
                &mut self.tema,
                &[(0, "Como Windows"), (1, "Claro"), (2, "Oscuro")],
            ));
            let mut fijo = 1;
            ui.add_enabled(
                false,
                Segmentos::nuevo("Letra", &mut fijo, &[(0, "Normal"), (1, "Grande")]),
            );
        });
        muestra(ui, "Interruptor", |ui| {
            for (i, nombre) in ["Descargas", "Escritorio"].into_iter().enumerate() {
                ui.add(Interruptor::nuevo(&mut self.prendido[i], nombre));
            }
            for mut v in [true, false] {
                ui.add_enabled(false, Interruptor::nuevo(&mut v, "Documentos"));
            }
        });
        muestra(ui, "Casilla", |ui| {
            for m in [Marca::No, Marca::Parcial, Marca::Si] {
                ui.add(Casilla::nueva(m, "Imágenes"));
            }
            if ui
                .add(Casilla::nueva(self.marca, "Marcar todos").con_texto())
                .clicked()
            {
                self.marca = match self.marca {
                    Marca::Si => Marca::No,
                    _ => Marca::Si,
                };
            }
            for m in [Marca::No, Marca::Parcial, Marca::Si] {
                ui.add(Casilla::nueva(m, "Imágenes").chica());
            }
            ui.add_enabled(false, Casilla::nueva(true, "No se puede").con_texto());
        });
        muestra(ui, "Opción", |ui| {
            for (i, nombre) in ["Dejar la más nueva", "Dejar la más vieja"]
                .into_iter()
                .enumerate()
            {
                let o = Opcion::nueva(self.se_queda[0] == i, nombre).con_texto();
                if ui.add(o).clicked() {
                    self.se_queda[0] = i;
                }
            }
            ui.add_enabled(false, Opcion::nueva(true, "No se puede").con_texto());
        });
    }

    fn campos(&mut self, ui: &mut Ui) {
        muestra(ui, "Buscador", |ui| {
            let b = Buscador::nuevo(&mut self.busca, "Buscar un archivo");
            ui.add(b.ancho(360.0));
            let mut otro = "vacaciones".to_owned();
            ui.add(Buscador::nuevo(&mut otro, "Buscar").ancho(260.0));
        });
        muestra(ui, "Buscador grande", |ui| {
            let b = Buscador::nuevo(&mut self.otro, "Buscar un archivo por su nombre");
            ui.add(b.grande().ancho(620.0));
        });
        muestra(ui, "Campo", |ui| {
            let c = Campo::nuevo(&mut self.campo, "Nombre de la carpeta");
            ui.add(c.ayuda("Facturas").ancho(300.0));
            let mut mal = "Fotos/2024".to_owned();
            let c = Campo::nuevo(&mut mal, "Nombre de la carpeta").ancho(300.0);
            ui.add(c.error(Some("No puede llevar una barra. Probá con “Fotos 2024”.")));
            let mut fijo = "Imágenes".to_owned();
            let c = Campo::nuevo(&mut fijo, "No se puede cambiar").ancho(200.0);
            ui.add_enabled(false, c);
        });
    }

    fn archivos(&mut self, ui: &mut Ui) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 40.0;
            ui.allocate_ui_with_layout(vec2(440.0, 620.0), abajo(), |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let raros = [
                    "Presentación final corregida (versión que sí va) para el lunes.pptx",
                    "家族写真 2024 夏休み 沖縄旅行 アルバム.jpg",
                    "🎉 fiesta de fin de año con toda la familia y amigos 🎂🎈.png",
                    "صور العائلة في الصيف.jpg",
                    "Фото с дачи 2025.jpeg",
                    "sin_extension_y_con_un_nombre_larguisimo_que_no_termina_nunca",
                    "a.b.c.d.tar.gz",
                ];
                for (i, nombre) in raros.into_iter().enumerate() {
                    let foto = match i {
                        0 => Miniatura::Categoria("Presentaciones"),
                        3 => Miniatura::Cargando,
                        5 => Miniatura::Categoria("Otros"),
                        6 => Miniatura::Categoria("Comprimidos"),
                        i => Miniatura::imagen(&self.fotos[i]),
                    };
                    let r = FilaArchivo::nueva(nombre, "1,2 MB, 3 de junio de 2025", foto)
                        .marcada(self.marcados[i])
                        .ultima(i == 6)
                        .mostrar_con_menu(ui, menu_de_archivo);
                    if r.casilla.is_some_and(|c| c.clicked()) {
                        self.marcados[i] = !self.marcados[i];
                    }
                }
                ui.add_space(20.0);
                for ancho in [420.0, 260.0, 160.0, 90.0, 44.0] {
                    ui.scope(|ui| {
                        ui.set_max_width(ancho);
                        ui.add(Nombre::nuevo(raros[0]));
                    });
                    ui.add_space(4.0);
                }
            });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(28.0, 22.0);
                let partes = CARPETAS.map(|c| (c.0, c.1));
                ui.horizontal_top(|ui| {
                    ui.add(
                        TarjetaCarpeta::nueva("Descargas", Some(1210))
                            .detalle("4,2 GB")
                            .partes(&partes),
                    );
                    ui.add(TarjetaCarpeta::nueva("Escritorio", None).partes(&partes));
                });
                ui.horizontal_top(|ui| {
                    ui.add(TarjetaCarpeta::nueva("Documentos", Some(0)).detalle("0 bytes"));
                    ui.add(
                        TarjetaCarpeta::nueva("Fotos del casamiento de Martín y Julia", Some(1))
                            .detalle("3 MB")
                            .partes(&[("Imágenes", 1)]),
                    );
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    Miniatura::imagen(&self.paisaje).mostrar(ui, vec2(100.0, 74.0));
                    Miniatura::Categoria("PDF").mostrar(ui, vec2(74.0, 74.0));
                    Miniatura::Cargando.mostrar(ui, vec2(100.0, 74.0));
                    Miniatura::imagen(&self.paisaje).mostrar(ui, vec2(36.0, 36.0));
                });
            });
        });
    }

    fn mosaicos(&mut self, ui: &mut Ui) {
        // Los casos difíciles, desordenados arriba y ordenados abajo.
        let casos: [(&str, Vec<Grupo>); 4] = [
            (
                "Una sola carpeta, 5.000 archivos",
                vec![Grupo::nuevo("Imágenes", 5000)],
            ),
            (
                "Doce archivos",
                vec![Grupo::nuevo("PDF", 7), Grupo::nuevo("Música", 5)],
            ),
            (
                "Por fecha",
                [("2026", 40), ("2025", 310), ("2024", 520), ("2023", 90)]
                    .map(|(a, n)| {
                        Grupo::mezclado(a, [("Imágenes", n / 2), ("PDF", n / 4), ("Videos", n / 4)])
                    })
                    .into(),
            ),
            (
                "Casi todo de uno",
                vec![
                    Grupo::nuevo("Imágenes", 9000),
                    Grupo::nuevo("Otros", 1),
                    Grupo::nuevo("PDF", 12),
                ],
            ),
        ];
        let base = ui.available_rect_before_wrap().min;
        for (i, (nombre, grupos)) in casos.into_iter().enumerate() {
            let zona = Rect::from_min_size(base + vec2(i as f32 * 272.0, 0.0), vec2(252.0, 640.0));
            let n = grupos.len();
            let mut m = Mosaico::nuevo("/casos", grupos);
            en(ui, zona, abajo(), |ui| {
                ui.add(Texto::nuevo(nombre).letra(Letra::Fuerte));
                ui.add(Texto::nuevo(m.leyenda()).letra(Letra::Detalle).suave());
            });
            let desorden = Rect::from_min_size(zona.min + vec2(0.0, 50.0), vec2(252.0, 250.0));
            let filas: Vec<Rect> = (0..n)
                .map(|f| {
                    Rect::from_min_size(
                        zona.min + vec2(0.0, 330.0 + 50.0 * f as f32),
                        vec2(252.0, 40.0),
                    )
                })
                .collect();
            let t = Tema::de(ui);
            for r in filas.iter().chain([&desorden]) {
                ui.painter().rect_filled(*r, 8, t.campo);
            }
            m.vista(ui, false);
            m.pintar(ui, desorden, &filas);
            m = Mosaico::nuevo("/casos", m.grupos().to_vec());
            m.vista(ui, true);
            m.pintar(ui, desorden, &filas);
        }
        ui.add_space(560.0);
        muestra(ui, "Hileras", |ui| {
            let todo = CARPETAS.map(|c| (c.0, c.1));
            ui.add(Hilera::nueva(&todo));
            ui.add(Hilera::nueva(&[
                ("Imágenes", 4),
                ("Comprimidos", 1),
                ("Música", 1),
            ]));
            ui.add(Hilera::nueva(&[("PDF", 2), ("Imágenes", 1)]).lado(10.0));
        });
    }

    fn preguntar(&mut self, ui: &mut Ui) {
        ui.add(Texto::titulo("Diálogo"));
        ui.add_space(12.0);
        if ui.add(Boton::nuevo("Preguntar otra vez")).clicked() {
            self.dialogo = true;
        }
        ui.add_space(12.0);
        ui.add(Texto::nuevo(match self.contestado {
            Some(Respuesta::Confirmar) => "Se deshizo.",
            Some(Respuesta::Cancelar) => "Quedó como estaba.",
            None => "",
        }));
        if self.dialogo {
            let r = Dialogo::nuevo("¿Deshacer lo de hoy a las 10:42?", "Deshacer")
                .texto(
                    "Los 1.210 archivos vuelven a donde estaban en Descargas. Si cambiaste alguno, \
                     vuelve con los cambios.",
                )
                .cancelar("Dejar como está")
                .mostrar(ui, "deshacer");
            if r.is_some() {
                self.contestado = r;
                self.dialogo = false;
            }
        }
    }
}

fn letras(ui: &mut Ui) {
    for letra in Letra::TODAS {
        muestra(ui, &format!("{letra:?}"), |ui| {
            ui.add(Texto::nuevo("1.210 archivos en Música, ¿ya está? Ñandú").letra(letra));
        });
        ui.add_space(-14.0);
    }
}

fn colores(ui: &mut Ui) {
    let t = Tema::de(ui);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 40.0;
        ui.vertical(|ui| {
            for categoria in nombres_de_categorias().into_iter().chain(["2024", COPIAS]) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    cuadro(ui, categoria, 24.0);
                    ui.add(Hilera::nueva(&[(categoria, 12)]).lado(9.0).maximo(12));
                    ui.add(Texto::nuevo(categoria));
                });
                ui.add_space(4.0);
            }
        });
        ui.vertical(|ui| {
            for (nombre, color) in [
                ("mesa", t.mesa),
                ("hoja", t.hoja),
                ("tinta", t.tinta),
                ("suave", t.suave),
                ("línea", t.linea),
                ("control", t.control),
                ("amarillo", t.amarillo),
                ("amarillo suave", t.amarillo_suave),
                ("campo", t.campo),
                ("tab", t.tab),
                ("segmento", t.segmento),
                ("ok", t.ok),
                ("ok suave", t.ok_suave),
                ("mal", t.mal),
                ("mal suave", t.mal_suave),
                ("atención", t.atencion),
            ] {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(52.0, 28.0), Sense::hover());
                    let borde = egui::Stroke::new(1.0, t.linea);
                    ui.painter()
                        .rect(rect, 7, color, borde, egui::StrokeKind::Outside);
                    ui.add(Texto::nuevo(nombre));
                });
                ui.add_space(6.0);
            }
        });
        ui.vertical(|ui| {
            for categoria in nombres_de_categorias() {
                cuadro(ui, categoria, 30.0);
                ui.add_space(1.0);
            }
        });
        cuadro(ui, "Imágenes", 74.0);
        cuadro(ui, "Juegos", 74.0);
    });
}

fn todos_los_iconos(ui: &mut Ui) {
    let t = Tema::de(ui);
    ui.horizontal(|ui| {
        for lado in [22.0, 46.0, 92.0, 160.0] {
            let (rect, _) = ui.allocate_exact_size(vec2(lado, lado * 38.0 / 44.0), Sense::hover());
            iconos::logo(ui.painter(), rect);
        }
    });
    ui.add_space(18.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 10.0);
        for &icono in Icono::TODOS {
            let (rect, _) = ui.allocate_exact_size(vec2(118.0, 74.0), Sense::hover());
            let mut x = rect.left() + 14.0;
            for lado in [16.0, 20.0, 36.0] {
                let c = pos2(x + lado / 2.0, rect.top() + 22.0);
                iconos::pintar_en(ui.painter(), c, lado, icono, t.tinta);
                x += lado + 9.0;
            }
            ui.painter().text(
                pos2(rect.center().x, rect.bottom() - 12.0),
                egui::Align2::CENTER_CENTER,
                format!("{icono:?}"),
                Letra::Detalle.fuente(),
                t.suave,
            );
        }
    });
}

fn avisos(ui: &mut Ui) {
    ui.set_max_width(760.0);
    ui.spacing_mut().item_spacing.y = 14.0;
    Aviso::nuevo(Tono::Bien, "Listo, 1.210 archivos en su lugar").mostrar(ui, |ui| {
        ui.add(Boton::nuevo("Deshacer").icono(Icono::Deshacer).chico());
    });
    Aviso::nuevo(Tono::Atencion, "Hay 3 archivos que se están usando")
        .detalle("Cerrá Word y volvé a intentar, o dejalos donde están.")
        .cerrable()
        .mostrar(ui, |ui| {
            ui.add(Boton::nuevo("Volver a intentar").chico());
        });
    Aviso::nuevo(Tono::Mal, "No se pudieron mover 12 archivos")
        .detalle(
            "El disco D se desconectó a mitad de camino. Los demás ya están en su lugar, y estos \
             12 siguen donde estaban. Conectalo de nuevo y seguimos desde ahí.",
        )
        .mostrar(ui, |ui| {
            ui.add(Boton::nuevo("Seguir ahora").chico());
            ui.add(Enlace::nuevo("Ver cuáles"));
        });
    ui.scope(|ui| {
        ui.set_max_width(400.0);
        Aviso::nuevo(Tono::Mal, "No se pudieron mover 12 archivos")
            .detalle("El disco D se desconectó a mitad de camino.")
            .cerrable()
            .mostrar(ui, |ui| {
                ui.add(Boton::nuevo("Seguir ahora").chico());
                ui.add(Enlace::nuevo("Ver cuáles"));
            });
    });
    Aviso::nuevo(Tono::Bien, "Se guardó la regla: los .xml van a Facturas").mostrar(ui, |_| {});
    ui.scope(|ui| {
        ui.set_max_width(552.0);
        Invitacion::nueva(
            "Que no se vuelva a desordenar",
            "Puedo guardar solo los archivos nuevos que lleguen a Descargas. Espero un día antes \
             de mover cada uno, así encontrás lo que acabás de bajar.",
            "Mantener Descargas ordenada",
        )
        .descartar("Ahora no")
        .mostrar(ui);
    });
}
