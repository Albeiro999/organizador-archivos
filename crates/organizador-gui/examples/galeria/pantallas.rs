//! Las otras pantallas del diseño, con datos inventados, para comparar lado a lado.

use super::*;

const CASA: &str = "C:\\Users\\Ana";

/// La hoja cuando no hay pestañas ni pie.
fn hoja_sola(ui: &Ui, ventana: Rect) -> Rect {
    let hoja = Rect::from_min_max(
        pos2(ventana.left() + 92.0, ventana.top() + 14.0),
        pos2(ventana.right() - 18.0, ventana.bottom() - 16.0),
    );
    ui.painter().rect_filled(hoja, 16, Tema::de(ui).hoja);
    hoja
}

fn linea(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, Tema::de(ui).linea);
}

fn chica(texto: impl Into<String>) -> Texto {
    Texto::nuevo(texto).letra(Letra::Chica).suave()
}

fn fuerte(texto: impl Into<String>) -> Texto {
    Texto::nuevo(texto).letra(Letra::Fuerte)
}

/// Algo a la izquierda y algo a la derecha, centrados en `alto`.
fn extremos(
    ui: &mut Ui,
    alto: f32,
    izquierda: impl FnOnce(&mut Ui),
    derecha: impl FnOnce(&mut Ui),
) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::hover());
    let mut lado = ui.new_child(
        UiBuilder::new()
            .id_salt("derecha")
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    derecha(&mut lado);
    let queda = rect.with_max_x(lado.min_rect().left() - 14.0);
    let mut lado = ui.new_child(
        UiBuilder::new()
            .id_salt("izquierda")
            .max_rect(queda)
            .layout(Layout::left_to_right(Align::Center)),
    );
    izquierda(&mut lado);
}

impl Galeria {
    pub fn inicio(&mut self, ui: &mut Ui, ventana: Rect) {
        self.riel(ui, ventana);
        let hoja = hoja_sola(ui, ventana).shrink2(vec2(56.0, 64.0));
        en(ui, hoja, abajo(), |ui| {
            ui.add(Texto::nuevo("¿Qué carpeta ordenamos?").letra(Letra::TituloInicio));
            ui.add_space(10.0);
            ui.add(
                Texto::nuevo(
                    "Primero te muestro cómo quedaría. No se mueve nada hasta que vos digas.",
                )
                .letra(Letra::BajadaInicio)
                .suave(),
            );
            ui.add_space(52.0);
            let partes = CARPETAS.map(|c| (c.0, c.1));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                for (nombre, cantidad, tamano) in [
                    ("Descargas", 1210, "4,2 GB"),
                    ("Escritorio", 38, "210 MB"),
                    ("Documentos", 96, "640 MB"),
                    ("Imágenes", 512, "2,9 GB"),
                ] {
                    let tarjeta = TarjetaCarpeta::nueva(nombre, Some(cantidad))
                        .detalle(tamano)
                        .partes(&partes);
                    ui.add(tarjeta);
                }
            });
            ui.add_space(46.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.add(Boton::nuevo("Elegir otra carpeta").icono(Icono::Carpeta));
                ui.add(Texto::nuevo("o arrastrala hasta acá").suave());
            });
        });
    }

    pub fn listo(&mut self, ui: &mut Ui, ventana: Rect) {
        let t = Tema::de(ui);
        self.riel(ui, ventana);
        let (tira, hoja, pie) = con_pestanas(ui, ventana);
        en(ui, tira, Layout::left_to_right(Align::Max), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            Pestana::nueva("Descargas", true)
                .icono(Icono::Tilde, t.ok)
                .mostrar(ui);
            Pestana::nueva("Escritorio", false)
                .cantidad("38")
                .mostrar(ui);
            ui.add(Pestana::agregar("Agregar carpeta"));
        });
        let cabeza = cabeza(hoja);
        en(ui, cabeza, abajo(), |ui| {
            ui.add(Texto::titulo("Listo, 1.210 archivos en su lugar"));
            ui.add_space(6.0);
            ui.add(Texto::nuevo("Quedaron en 9 carpetas dentro de Descargas.").suave());
        });
        en(ui, cabeza, Layout::right_to_left(Align::Min), |ui| {
            ui.add(Boton::nuevo("Deshacer").icono(Icono::Deshacer));
        });
        let filas = Rect::from_min_max(
            hoja.min + vec2(14.0, 100.0),
            pos2(hoja.left() + 470.0, hoja.bottom()),
        );
        let mut zonas = Vec::new();
        en(ui, filas, abajo(), |ui| {
            for (carpeta, n, _) in CARPETAS {
                let r = FilaCarpeta::nueva(carpeta, format!("{n} archivos")).mostrar(ui);
                zonas.push(r.zona);
            }
        });
        self.mosaico.vista(ui, true);
        self.mosaico.pintar(ui, filas, &zonas);

        let derecha = Rect::from_min_max(
            pos2(hoja.left() + 492.0, hoja.top() + 105.0),
            hoja.max - vec2(26.0, 0.0),
        );
        en(ui, derecha, abajo(), |ui| {
            Invitacion::nueva(
                "Que no se vuelva a desordenar",
                "Puedo guardar solo los archivos nuevos que lleguen a Descargas. Espero un día \
                 antes de mover cada uno, así encontrás lo que acabás de bajar.",
                "Mantener Descargas ordenada",
            )
            .mostrar(ui);
            ui.add_space(24.0);
            linea(ui);
            ui.add_space(18.0);
            ui.add(Texto::seccion("12 archivos se quedaron donde estaban"));
            ui.add_space(6.0);
            ui.add(
                Texto::parrafo(
                    "9 accesos directos, 2 descargas sin terminar y 1 documento abierto en Word.",
                )
                .suave(),
            );
            ui.add_space(10.0);
            ui.add(Enlace::nuevo("Ver cuáles"));
        });
        en(ui, pie, Layout::left_to_right(Align::Center), |ui| {
            ui.add(Texto::nuevo("Podés deshacerlo cuando quieras desde Historial.").suave());
        });
        en(ui, pie, Layout::right_to_left(Align::Center), |ui| {
            ui.add(BotonPrincipal::nuevo("Abrir Descargas"));
        });
    }

    pub fn automatico(&mut self, ui: &mut Ui, ventana: Rect) {
        self.parte = Parte::Automatico;
        self.riel(ui, ventana);
        let hoja = hoja_sola(ui, ventana).shrink2(vec2(34.0, 30.0));
        en(ui, hoja, abajo(), |ui| {
            ui.add(Texto::titulo("Carpetas que se mantienen ordenadas"));
            ui.add_space(8.0);
            ui.add(
                Texto::nuevo("Organizador revisa estas carpetas aunque la ventana esté cerrada.")
                    .letra(Letra::Bajada)
                    .suave(),
            );
        });
        let izquierda = Rect::from_min_size(hoja.min + vec2(0.0, 84.0), vec2(560.0, 500.0));
        en(ui, izquierda, abajo(), |ui| {
            let carpetas = [
                (
                    "Descargas",
                    "Downloads",
                    "Guardó 14 archivos esta semana. La última vez, hoy a las 9:20.",
                ),
                (
                    "Escritorio",
                    "OneDrive\\Escritorio",
                    "Hay 7 archivos sueltos. Te aviso el lunes.",
                ),
                ("Documentos", "Documents", ""),
            ];
            for (i, (nombre, ruta, como_va)) in carpetas.into_iter().enumerate() {
                ui.add_space(18.0);
                ui.horizontal_top(|ui| self.carpeta_automatica(ui, i, nombre, ruta, como_va));
                ui.add_space(18.0);
                linea(ui);
            }
            ui.add_space(18.0);
            ui.add(Boton::nuevo("Agregar carpeta").icono(Icono::Mas));
        });
        let derecha = Rect::from_min_max(hoja.min + vec2(600.0, 84.0), hoja.max);
        en(ui, derecha, abajo(), |ui| {
            ui.add(Texto::subtitulo("Lo que hizo solo"));
            for (cuando, que, partes) in [
                (
                    "Hoy, 9:20",
                    "3 archivos de Descargas",
                    &[("PDF", 2), ("Imágenes", 1)][..],
                ),
                (
                    "Ayer, 18:05",
                    "6 archivos de Descargas",
                    &[("Imágenes", 4), ("Comprimidos", 1), ("Música", 1)],
                ),
                (
                    "Martes, 11:40",
                    "5 archivos de Descargas",
                    &[("Documentos", 3), ("Videos", 2)],
                ),
            ] {
                extremos(
                    ui,
                    66.0,
                    |ui| {
                        ui.vertical(|ui| {
                            ui.add_space(14.0);
                            ui.add(fuerte(que));
                            ui.add(chica(cuando));
                        });
                    },
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 9.0;
                        let deshacer =
                            BotonIcono::nuevo(Icono::Deshacer, format!("Deshacer {que}"));
                        ui.add_space(-5.0);
                        ui.add(deshacer.chico().suave());
                        ui.add(Hilera::nueva(partes).lado(10.0));
                    },
                );
                linea(ui);
            }
            ui.add_space(22.0);
            let marco = egui::Frame::new()
                .fill(Tema::de(ui).campo)
                .corner_radius(14)
                .inner_margin(egui::Margin::symmetric(18, 16));
            marco.show(ui, |ui| {
                extremos(
                    ui,
                    55.0,
                    |ui| {
                        ui.vertical(|ui| {
                            ui.add(fuerte("Abrir al iniciar Windows"));
                            ui.add(chica(
                                "Hace falta para que funcione siempre. Usa muy poca memoria.",
                            ));
                        });
                    },
                    |ui| {
                        ui.add(Interruptor::nuevo(
                            &mut self.prendido[3],
                            "Abrir al iniciar Windows",
                        ));
                    },
                );
            });
        });
    }

    fn carpeta_automatica(
        &mut self,
        ui: &mut Ui,
        i: usize,
        nombre: &str,
        ruta: &str,
        como_va: &str,
    ) {
        let t = Tema::de(ui);
        ui.spacing_mut().item_spacing.x = 14.0;
        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        ui.painter().rect_filled(rect, 11, t.amarillo);
        iconos::pintar_en(
            ui.painter(),
            rect.center(),
            22.0,
            Icono::Carpeta,
            t.sobre_amarillo,
        );
        ui.vertical(|ui| {
            ui.set_width(446.0);
            ui.add(Texto::seccion(nombre));
            ui.add(
                Nombre::nuevo(&format!("{CASA}\\{ruta}"))
                    .letra(Letra::Chica)
                    .suave(),
            );
            if self.prendido[i] {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.add(Segmentos::nuevo(
                        format!("Qué hacer con {nombre}"),
                        &mut self.solo[i],
                        &[(false, "Avisarme"), (true, "Ordenar sola")],
                    ));
                    let cada = [(0, "Después de 1 día"), (1, "Una vez por semana")];
                    Desplegable::nuevo(cada[self.cada[i]].1)
                        .nombre("Cuándo")
                        .elegir(ui, &mut self.cada[i], &cada);
                });
                ui.add_space(10.0);
                ui.add(chica(como_va));
            }
        });
        let nombre = format!("Mantener {nombre} ordenada");
        ui.add(Interruptor::nuevo(&mut self.prendido[i], nombre));
    }

    pub fn copias(&mut self, ui: &mut Ui, ventana: Rect) {
        self.parte = Parte::Copias;
        self.riel(ui, ventana);
        let pie = pie(ventana);
        let hoja = Rect::from_min_max(
            pos2(pie.left(), ventana.top() + 14.0),
            pos2(pie.right(), pie.top() - 16.0),
        );
        ui.painter().rect_filled(hoja, 16, Tema::de(ui).hoja);
        let dentro = hoja.shrink2(vec2(34.0, 30.0));
        en(ui, dentro, abajo(), |ui| {
            ui.add(Texto::titulo("38 archivos están repetidos"));
            ui.add_space(8.0);
            ui.add(
                Texto::nuevo(
                    "Son idénticos por dentro, aunque tengan otro nombre. Elegí cuál se queda en \
                     su lugar.",
                )
                .letra(Letra::Bajada)
                .suave(),
            );
        });
        en(ui, dentro, Layout::right_to_left(Align::Min), |ui| {
            Desplegable::nuevo("Descargas y Documentos").mostrar(ui, |ui| {
                let _ = ui.add(ItemMenu::nuevo("Descargas").elegido(true));
                let _ = ui.add(ItemMenu::nuevo("Documentos").elegido(true));
            });
        });
        // Nombre, tamaño, dibujo y dónde está cada copia.
        type Iguales<'a> = (&'a str, &'a str, Miniatura<'a>, &'a [(&'a str, &'a str)]);
        let grupos: [Iguales; 3] = [
            (
                "Asado cumple Nico.jpg",
                "3 copias de 4,2 MB",
                Miniatura::imagen(&self.paisaje),
                &[
                    ("Descargas › Asado cumple Nico.jpg", "14 de noviembre"),
                    ("Descargas › Asado cumple Nico (1).jpg", "14 de noviembre"),
                    (
                        "Documentos › Fotos › IMG-20261114-WA0032.jpg",
                        "20 de noviembre",
                    ),
                ],
            ),
            (
                "Factura luz octubre.pdf",
                "2 copias de 312 KB",
                Miniatura::Categoria("PDF"),
                &[
                    (
                        "Documentos › Casa › Factura luz octubre.pdf",
                        "3 de octubre",
                    ),
                    ("Descargas › factura (3).pdf", "9 de octubre"),
                ],
            ),
            (
                "Clase 04 grabada.mp4",
                "2 copias de 640 MB",
                Miniatura::Categoria("Videos"),
                &[
                    ("Descargas › Clase 04 grabada.mp4", "2 de septiembre"),
                    ("Documentos › Facultad › Clase 04.mp4", "5 de septiembre"),
                ],
            ),
        ];
        let lista = dentro.with_min_y(dentro.top() + 71.0);
        en(ui, lista, abajo(), |ui| {
            for (g, (nombre, tamano, foto, copias)) in grupos.into_iter().enumerate() {
                ui.add_space(18.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    foto.mostrar(ui, vec2(100.0, 74.0));
                    ui.vertical(|ui| {
                        extremos(
                            ui,
                            20.4,
                            |ui| {
                                ui.add(Nombre::nuevo(nombre).letra(Letra::Seccion));
                            },
                            |ui| {
                                ui.add(Texto::nuevo(tamano).suave());
                            },
                        );
                        for (i, (ruta, fecha)) in copias.iter().enumerate() {
                            ui.add_space(11.0);
                            extremos(
                                ui,
                                20.0,
                                |ui| {
                                    let opcion = Opcion::nueva(self.se_queda[g] == i, *ruta);
                                    if ui.add(opcion.con_texto()).clicked() {
                                        self.se_queda[g] = i;
                                    }
                                },
                                |ui| {
                                    ui.add(chica(*fecha));
                                },
                            );
                        }
                    });
                });
                ui.add_space(18.0);
                linea(ui);
            }
        });
        en(ui, pie, Layout::left_to_right(Align::Center), |ui| {
            ui.add(
                Texto::nuevo("Las demás van a la carpeta “Copias para revisar”. No se borra nada.")
                    .suave(),
            );
        });
        en(ui, pie, Layout::right_to_left(Align::Center), |ui| {
            ui.add(BotonPrincipal::nuevo("Apartar 38 copias, 1,9 GB"));
        });
    }

    pub fn historial(&mut self, ui: &mut Ui, ventana: Rect) {
        self.parte = Parte::Historial;
        self.riel(ui, ventana);
        let hoja = hoja_sola(ui, ventana).shrink2(vec2(34.0, 30.0));
        en(ui, hoja, abajo(), |ui| {
            ui.add(Texto::titulo("¿Buscás algo que se movió?"));
            ui.add_space(18.0);
            let buscador = Buscador::nuevo(&mut self.busca, "Buscar un archivo por su nombre");
            ui.add(buscador.grande().ancho(620.0));
            ui.add_space(14.0);
            let marco = egui::Frame::new()
                .fill(Tema::de(ui).campo)
                .corner_radius(14)
                .inner_margin(egui::Margin::symmetric(18, 4));
            marco.show(ui, |ui| {
                ui.set_width(584.0);
                for (i, (nombre, categoria, donde)) in [
                    (
                        "Presupuesto baño (2).pdf",
                        "PDF",
                        "Está en Descargas › PDF desde hoy, 10:42",
                    ),
                    (
                        "presupuesto_mudanza.xlsx",
                        "Planillas",
                        "Está en Descargas › Planillas desde 12 de diciembre",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    if i > 0 {
                        linea(ui);
                    }
                    ui.add_space(12.0);
                    extremos(
                        ui,
                        38.0,
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            cuadro(ui, categoria, 34.0);
                            ui.vertical(|ui| {
                                ui.add(Nombre::nuevo(nombre).letra(Letra::Fuerte));
                                ui.add(chica(donde));
                            });
                        },
                        |ui| {
                            ui.add(Boton::nuevo("Mostrar").chico());
                        },
                    );
                    ui.add_space(12.0);
                }
            });
            ui.add_space(34.0);
            ui.add(Texto::subtitulo("Todo lo que se ordenó"));
            ui.add_space(6.0);
            for (cuando, que, partes, estado, se_puede) in [
                (
                    "Hoy, 10:42",
                    "1.210 archivos de Descargas",
                    &CARPETAS.map(|c| (c.0, c.1))[..],
                    "",
                    true,
                ),
                (
                    "Ayer, 18:05",
                    "6 archivos de Descargas",
                    &[("Imágenes", 4), ("Comprimidos", 1), ("Música", 1)],
                    "Automático",
                    true,
                ),
                (
                    "12 de diciembre",
                    "38 archivos de Escritorio",
                    &[("Documentos", 19), ("Imágenes", 13), ("Planillas", 6)],
                    "Deshecho",
                    false,
                ),
                (
                    "3 de diciembre",
                    "14 copias apartadas",
                    &[("Imágenes", 9), ("PDF", 5)],
                    "",
                    true,
                ),
            ] {
                extremos(
                    ui,
                    66.0,
                    |ui| {
                        columna(ui, 146.0, |ui| {
                            ui.add(Texto::nuevo(cuando).suave());
                        });
                        ui.add(fuerte(que));
                    },
                    |ui| {
                        columna(ui, 130.0, |ui| {
                            if se_puede {
                                let b = Boton::nuevo("Deshacer").icono(Icono::Deshacer).chico();
                                let _ = ui.add(b);
                            }
                        });
                        columna(ui, 134.0, |ui| {
                            ui.add(chica(estado));
                        });
                        columna(ui, 164.0, |ui| {
                            ui.add(Hilera::nueva(partes));
                        });
                    },
                );
                linea(ui);
            }
        });
    }

    pub fn ajustes(&mut self, ui: &mut Ui, ventana: Rect) {
        self.parte = Parte::Ajustes;
        self.riel(ui, ventana);
        let hoja = hoja_sola(ui, ventana).shrink2(vec2(34.0, 30.0));
        en(ui, hoja, abajo(), |ui| {
            ui.add(Texto::titulo("Ajustes"));
        });
        let izquierda = Rect::from_min_size(hoja.min + vec2(0.0, 48.0), vec2(500.0, 600.0));
        en(ui, izquierda, abajo(), |ui| {
            ajuste(ui, "Colores", "", |ui| {
                ui.add(Segmentos::nuevo(
                    "Colores",
                    &mut self.tema,
                    &[(0, "Como Windows"), (1, "Claro"), (2, "Oscuro")],
                ));
            });
            ajuste(ui, "Tamaño de letra", "", |ui| {
                ui.add(Segmentos::nuevo(
                    "Tamaño de letra",
                    &mut self.letra,
                    &[(0, "Normal"), (1, "Grande"), (2, "Más grande")],
                ));
            });
            ajuste(
                ui,
                "Cantidad de carpetas",
                "Simples junta PDF, planillas y textos en Documentos.",
                |ui| {
                    ui.add(Segmentos::nuevo(
                        "Cantidad de carpetas",
                        &mut self.simples,
                        &[(false, "Detalladas"), (true, "Simples")],
                    ));
                },
            );
            for (i, (que, detalle)) in [
                (
                    "Mover también accesos directos",
                    "Los íconos del Escritorio que abren programas.",
                ),
                (
                    "Clic derecho en cualquier carpeta",
                    "Agrega “Ordenar con Organizador” al Explorador.",
                ),
                (
                    "Avisar cuando haya una versión nueva",
                    "Consulta GitHub una vez por semana. No envía datos tuyos.",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                ajuste(ui, que, detalle, |ui| {
                    ui.add(Interruptor::nuevo(&mut self.ajustes[i], que));
                });
            }
        });
        let derecha = Rect::from_min_max(hoja.min + vec2(544.0, 65.0), hoja.max);
        en(ui, derecha, abajo(), |ui| {
            ui.add(Texto::subtitulo("Tus reglas"));
            ui.add_space(6.0);
            ui.add(Texto::parrafo("Se crean al corregir un archivo con “Siempre así”.").suave());
            ui.add_space(8.0);
            for (cual, donde) in [
                ("Los .xml", "van a Facturas"),
                ("Si el nombre dice “recibo”", "va a Casa › Recibos"),
                ("Los .blend", "no se mueven"),
            ] {
                extremos(
                    ui,
                    46.0,
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.add(fuerte(cual));
                        ui.add(Texto::nuevo(donde).suave());
                    },
                    |ui| {
                        ui.add(Enlace::nuevo("Quitar").suave());
                    },
                );
                linea(ui);
            }
            ui.add_space(36.0);
            ui.add(Texto::seccion("Organizador de archivos 2.0"));
            ui.add_space(6.0);
            ui.add(
                Texto::parrafo(
                    "Programa libre, sin publicidad ni cuenta. Tus archivos nunca salen de esta \
                     computadora.",
                )
                .suave(),
            );
        });
    }
}

/// Un lugar de ancho fijo, para que lo de una fila quede debajo de lo de la otra.
fn columna(ui: &mut Ui, ancho: f32, f: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(vec2(ancho, 40.0), Sense::hover());
    en(ui, rect, Layout::left_to_right(Align::Center), f);
}

fn ajuste(ui: &mut Ui, que: &str, detalle: &str, control: impl FnOnce(&mut Ui)) {
    ui.add_space(16.0);
    let alto = match detalle.len() {
        0 => 40.0,
        48.. if detalle.starts_with("Simples") => 58.0,
        _ => 40.0,
    };
    extremos(
        ui,
        alto,
        |ui| {
            ui.set_max_width(ui.available_width() - 14.0);
            ui.vertical(|ui| {
                if detalle.is_empty() {
                    ui.add_space(10.0);
                }
                ui.add(fuerte(que));
                if !detalle.is_empty() {
                    ui.add_space(2.0);
                    ui.add(chica(detalle));
                }
            });
        },
        control,
    );
    ui.add_space(16.0);
    linea(ui);
}
