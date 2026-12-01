"""Interfaz gráfica (tkinter/ttk) del organizador.

Toda la lógica vive en ``controlador``; acá solo hay widgets. Las tareas largas
corren en un hilo y devuelven el resultado al hilo de la interfaz mediante una
cola (nunca se tocan widgets desde el hilo secundario).
"""

from __future__ import annotations

import os
import queue
import sys
import threading
import time
import tkinter as tk
from tkinter import filedialog, messagebox, ttk
from typing import Any, Callable, List, Optional

from . import controlador, historial, nucleo

TITULO = "Organizador de archivos"


def _elegir_tema(estilo: ttk.Style) -> None:
    preferido = {"win32": "vista", "darwin": "aqua"}.get(sys.platform, "clam")
    disponibles = estilo.theme_names()
    if preferido in disponibles:
        estilo.theme_use(preferido)
    elif "clam" in disponibles:
        estilo.theme_use("clam")


class App:
    """Ventana principal."""

    def __init__(self, root: tk.Tk) -> None:
        self.root = root
        self.carpetas: List[str] = []
        self.plan_vigente: Optional[controlador.ResultadoPlanes] = None
        self.ocupado = False
        self._abrir_grupos = False
        self._version = 0  # se incrementa con cada cambio que invalida la vista previa
        self._cola: "queue.Queue[Any]" = queue.Queue()
        self._ventana_historial: Optional["VentanaHistorial"] = None

        root.title(TITULO)
        root.geometry("920x720")
        root.minsize(680, 520)
        self.estilo = ttk.Style(root)
        _elegir_tema(self.estilo)
        self.estilo.configure("Primario.TButton", font=("TkDefaultFont", 10, "bold"))

        self.var_modo = tk.StringVar(value="tipo")
        self.var_recursivo = tk.BooleanVar(value=False)
        self.var_ocultos = tk.BooleanVar(value=False)
        self.var_estado = tk.StringVar(value="Agregá una o más carpetas para empezar.")
        for v in (self.var_modo, self.var_recursivo, self.var_ocultos):
            v.trace_add("write", lambda *_: self._invalidar())

        self._construir()
        self._actualizar_botones()

    # ------------------------------------------------------------ construcción

    def _construir(self) -> None:
        raiz = self.root
        raiz.columnconfigure(0, weight=1)
        raiz.rowconfigure(3, weight=1)
        pad = {"padx": 12}

        # Carpetas
        caja = ttk.LabelFrame(raiz, text="Carpetas a ordenar", padding=8)
        caja.grid(row=0, column=0, sticky="ew", pady=(12, 6), **pad)
        caja.columnconfigure(0, weight=1)
        self.lista = tk.Listbox(caja, height=3, activestyle="none", exportselection=False,
                                selectmode="extended", borderwidth=1, relief="solid",
                                highlightthickness=0)
        self.lista.grid(row=0, column=0, rowspan=2, sticky="nsew")
        sb = ttk.Scrollbar(caja, orient="vertical", command=self.lista.yview)
        sb.grid(row=0, column=1, rowspan=2, sticky="ns")
        self.lista.configure(yscrollcommand=sb.set)
        self.btn_agregar = ttk.Button(caja, text="Agregar carpeta…", command=self.pedir_carpeta)
        self.btn_agregar.grid(row=0, column=2, sticky="ew", padx=(10, 0))
        self.btn_quitar = ttk.Button(caja, text="Quitar", command=self.quitar_seleccionadas)
        self.btn_quitar.grid(row=1, column=2, sticky="ew", padx=(10, 0), pady=(6, 0))

        # Opciones
        opc = ttk.LabelFrame(raiz, text="Opciones", padding=8)
        opc.grid(row=1, column=0, sticky="ew", pady=6, **pad)
        ttk.Label(opc, text="Ordenar por:").grid(row=0, column=0, padx=(0, 8))
        self.radios = []
        for i, (etiqueta, valor) in enumerate(controlador.ETIQUETAS_MODO, start=1):
            r = ttk.Radiobutton(opc, text=etiqueta, value=valor, variable=self.var_modo)
            r.grid(row=0, column=i, padx=6)
            self.radios.append(r)
        self.chk_rec = ttk.Checkbutton(opc, text="Incluir subcarpetas", variable=self.var_recursivo)
        self.chk_rec.grid(row=1, column=0, columnspan=2, sticky="w", pady=(8, 0))
        self.chk_oc = ttk.Checkbutton(opc, text="Incluir archivos ocultos", variable=self.var_ocultos)
        self.chk_oc.grid(row=1, column=2, columnspan=2, sticky="w", pady=(8, 0))

        # Acciones
        acc = ttk.Frame(raiz)
        acc.grid(row=2, column=0, sticky="ew", pady=6, **pad)
        acc.columnconfigure(2, weight=1)
        self.btn_previa = ttk.Button(acc, text="Vista previa", command=self.vista_previa)
        self.btn_previa.grid(row=0, column=0)
        self.btn_ordenar = ttk.Button(acc, text="Ordenar ahora", style="Primario.TButton",
                                      command=self.ordenar)
        self.btn_ordenar.grid(row=0, column=1, padx=(8, 0))
        self.btn_deshacer = ttk.Button(acc, text="Deshacer último", command=self.deshacer_ultimo)
        self.btn_deshacer.grid(row=0, column=3, padx=(0, 8))
        self.btn_historial = ttk.Button(acc, text="Historial…", command=self.abrir_historial)
        self.btn_historial.grid(row=0, column=4)

        # Vista previa
        marco = ttk.Frame(raiz)
        marco.grid(row=3, column=0, sticky="nsew", pady=6, **pad)
        marco.columnconfigure(0, weight=1)
        marco.rowconfigure(0, weight=1)
        self.arbol = ttk.Treeview(marco, columns=("destino",), selectmode="browse", height=8)
        self.arbol.heading("#0", text="Carpeta / archivo original", anchor="w")
        self.arbol.heading("destino", text="Destino", anchor="w")
        self.arbol.column("#0", width=380, stretch=True)
        self.arbol.column("destino", width=300, stretch=True)
        self.arbol.grid(row=0, column=0, sticky="nsew")
        vs = ttk.Scrollbar(marco, orient="vertical", command=self.arbol.yview)
        vs.grid(row=0, column=1, sticky="ns")
        hs = ttk.Scrollbar(marco, orient="horizontal", command=self.arbol.xview)
        hs.grid(row=1, column=0, sticky="ew")
        self.arbol.configure(yscrollcommand=vs.set, xscrollcommand=hs.set)

        # Mensajes
        msg = ttk.LabelFrame(raiz, text="Mensajes", padding=6)
        msg.grid(row=4, column=0, sticky="ew", pady=6, **pad)
        msg.columnconfigure(0, weight=1)
        self.mensajes = tk.Text(msg, height=3, wrap="word", state="disabled", borderwidth=0,
                                highlightthickness=0, font="TkDefaultFont")
        self.mensajes.grid(row=0, column=0, sticky="ew")
        ms = ttk.Scrollbar(msg, orient="vertical", command=self.mensajes.yview)
        ms.grid(row=0, column=1, sticky="ns")
        self.mensajes.configure(yscrollcommand=ms.set)
        self.mensajes.tag_configure("error", foreground="#b00020")
        self.mensajes.tag_configure("aviso", foreground="#8a5a00")
        self.mensajes.tag_configure("ok", foreground="#1b6e2e")

        # Estado
        barra = ttk.Frame(raiz, padding=(12, 4))
        barra.grid(row=5, column=0, sticky="ew")
        barra.columnconfigure(0, weight=1)
        ttk.Label(barra, textvariable=self.var_estado, anchor="w").grid(row=0, column=0, sticky="ew")
        self.progreso = ttk.Progressbar(barra, mode="indeterminate", length=120)
        self.progreso.grid(row=0, column=1, padx=(8, 0))
        self.progreso.grid_remove()

    # ------------------------------------------------------------------ estado

    def _actualizar_botones(self) -> None:
        libre = "disabled" if self.ocupado else "normal"
        for w in (self.btn_agregar, self.btn_quitar, self.btn_previa, self.btn_deshacer,
                  self.btn_historial, self.chk_rec, self.chk_oc, *self.radios):
            w.configure(state=libre)
        self.btn_previa.configure(state="disabled" if self.ocupado or not self.carpetas else "normal")
        listo = (not self.ocupado and self.plan_vigente is not None
                 and self.plan_vigente.total > 0)
        self.btn_ordenar.configure(state="normal" if listo else "disabled")
        self.lista.configure(state="disabled" if self.ocupado else "normal")

    def _invalidar(self) -> None:
        """Cualquier cambio de carpetas u opciones descarta la vista previa."""
        self._version += 1
        self.plan_vigente = None
        self.arbol.delete(*self.arbol.get_children())
        if hasattr(self, "btn_ordenar"):
            self._actualizar_botones()

    def _estado(self, texto: str) -> None:
        self.var_estado.set(texto)

    def limpiar_mensajes(self) -> None:
        self.mensajes.configure(state="normal")
        self.mensajes.delete("1.0", "end")
        self.mensajes.configure(state="disabled")

    def mensaje(self, texto: str, etiqueta: str = "") -> None:
        self.mensajes.configure(state="normal")
        self.mensajes.insert("end", texto + "\n", etiqueta)
        self.mensajes.configure(state="disabled")
        self.mensajes.see("end")

    def texto_mensajes(self) -> str:
        return self.mensajes.get("1.0", "end").strip()

    # ---------------------------------------------------------------- carpetas

    def pedir_carpeta(self) -> None:
        ruta = filedialog.askdirectory(parent=self.root, title="Elegí la carpeta a ordenar",
                                       mustexist=True)
        if ruta:
            self.agregar_carpeta(ruta)

    def agregar_carpeta(self, ruta: str) -> bool:
        ruta = str(ruta)
        clave = os.path.normcase(os.path.abspath(ruta)).casefold()
        if any(os.path.normcase(os.path.abspath(c)).casefold() == clave for c in self.carpetas):
            self._estado("Esa carpeta ya está en la lista.")
            return False
        self.carpetas.append(ruta)
        self.lista.insert("end", ruta)
        self._estado(f"{controlador.plural(len(self.carpetas), 'carpeta', 'carpetas')} en la lista.")
        self._invalidar()
        return True

    def quitar_seleccionadas(self) -> None:
        indices = sorted(self.lista.curselection(), reverse=True)
        if not indices:
            self._estado("Elegí en la lista la carpeta que querés quitar.")
            return
        for i in indices:
            self.lista.delete(i)
            del self.carpetas[i]
        self._estado(f"{controlador.plural(len(self.carpetas), 'carpeta', 'carpetas')} en la lista.")
        self._invalidar()

    def _opciones(self) -> nucleo.Opciones:
        return nucleo.Opciones(recursivo=self.var_recursivo.get(),
                               incluir_ocultos=self.var_ocultos.get())

    # ------------------------------------------------------------------ hilos

    def _ejecutar(self, tarea: Callable[[], Any], al_terminar: Callable[[Any], None],
                  texto: str) -> None:
        """Corre ``tarea`` en un hilo y llama a ``al_terminar(resultado)`` en el hilo de la UI."""
        if self.ocupado:
            return
        self.ocupado = True
        self._estado(texto)
        self.progreso.grid()
        self.progreso.start(12)
        self._actualizar_botones()

        def trabajo() -> None:
            try:
                self._cola.put((al_terminar, tarea(), None))
            except BaseException as e:  # se informa en el hilo de la UI
                self._cola.put((al_terminar, None, e))

        threading.Thread(target=trabajo, daemon=True).start()
        self.root.after(40, self._sondear)

    def _sondear(self) -> None:
        try:
            al_terminar, resultado, error = self._cola.get_nowait()
        except queue.Empty:
            self.root.after(40, self._sondear)
            return
        self.ocupado = False
        self.progreso.stop()
        self.progreso.grid_remove()
        try:
            if error is not None:
                self._error_inesperado(error)
            else:
                al_terminar(resultado)
        except Exception as e:  # nunca dejar la ventana bloqueada
            self._error_inesperado(e)
        finally:
            self._actualizar_botones()

    def esperar(self, timeout: float = 15.0) -> None:
        """Bombea eventos hasta que termine la tarea en curso (útil en tests)."""
        limite = time.monotonic() + timeout
        while self.ocupado:
            if time.monotonic() > limite:
                raise TimeoutError("La tarea no terminó a tiempo.")
            self.root.update()
            time.sleep(0.005)

    def _error_inesperado(self, e: BaseException) -> None:
        detalle = str(e) or e.__class__.__name__
        self._estado("Ocurrió un error inesperado.")
        self.mensaje(f"Error inesperado: {detalle}", "error")
        messagebox.showerror(TITULO, f"Ocurrió un error inesperado:\n\n{detalle}\n\n"
                                     "No se perdió ningún archivo: lo ya movido quedó en el historial.",
                             parent=self.root)

    # ------------------------------------------------------------ vista previa

    def vista_previa(self) -> None:
        if not self.carpetas:
            self._estado("Agregá al menos una carpeta.")
            return
        version = self._version
        carpetas, modo, opciones = list(self.carpetas), self.var_modo.get(), self._opciones()
        self._ejecutar(lambda: controlador.planificar_carpetas(carpetas, modo, opciones),
                       lambda res: self._mostrar_previa(res, version),
                       "Calculando la vista previa…")

    def _mostrar_previa(self, res: controlador.ResultadoPlanes, version: int) -> None:
        if version != self._version:
            return  # cambió algo mientras se calculaba: resultado viejo
        self.limpiar_mensajes()
        self.arbol.delete(*self.arbol.get_children())
        self._abrir_grupos = res.total <= 60  # con pocos archivos se muestra todo desplegado
        for nodo in controlador.construir_arbol(res.planes):
            self._insertar(nodo, "")
        for e in res.errores:
            self.mensaje(f"Carpeta rechazada: {e}", "error")
        for a in res.avisos:
            self.mensaje(f"Aviso: {a}", "aviso")
        self.plan_vigente = res
        if res.total:
            self._estado(f"Vista previa lista: {controlador.plural(res.total, 'archivo', 'archivos')} "
                         "para mover. Todavía no se movió nada.")
        else:
            self.mensaje("No hay archivos para mover.", "aviso")
            self._estado("No hay archivos para mover.")

    def _insertar(self, nodo: controlador.Nodo, padre: str) -> None:
        iid = self.arbol.insert(padre, "end", text=nodo.texto, values=(nodo.destino,),
                                open=nodo.tipo == "raiz" or (nodo.tipo == "grupo" and self._abrir_grupos))
        for h in nodo.hijos:
            self._insertar(h, iid)

    # ------------------------------------------------------------------ ordenar

    def ordenar(self) -> None:
        if self.ocupado or self.plan_vigente is None or self.plan_vigente.total == 0:
            return
        total = self.plan_vigente.total
        if not messagebox.askyesno(
                TITULO,
                f"¿Mover {controlador.plural(total, 'archivo', 'archivos')}?\n\n"
                "Después podés revertirlo con \"Deshacer último\".",
                parent=self.root):
            self._estado("Cancelado: no se movió nada.")
            return
        carpetas, modo, opciones = list(self.carpetas), self.var_modo.get(), self._opciones()
        self._ejecutar(lambda: controlador.planificar_y_aplicar(carpetas, modo, opciones),
                       self._terminar_ordenar, "Moviendo archivos…")

    def _terminar_ordenar(self, resultado) -> None:
        planes, resumen = resultado
        self.limpiar_mensajes()
        self._invalidar()
        for e in planes.errores:
            self.mensaje(f"Carpeta rechazada: {e}", "error")
        for a in planes.avisos:
            self.mensaje(f"Aviso: {a}", "aviso")
        for d in resumen.detalles():
            self.mensaje(d, "error")
        self.mensaje(resumen.mensaje(), "ok" if not resumen.fallos else "aviso")
        self._estado(resumen.mensaje() + " Podés revertirlo con \"Deshacer último\".")
        self._refrescar_historial()

    # ------------------------------------------------------------------ deshacer

    def deshacer_ultimo(self) -> None:
        ultimo = historial.ultimo()
        if ultimo is None:
            self._estado("No hay operaciones para deshacer.")
            self.mensaje("No hay operaciones para deshacer.", "aviso")
            return
        n = len(ultimo.get("movimientos", []))
        if not messagebox.askyesno(
                TITULO,
                f"¿Deshacer la última operación?\n\n{controlador.plural(n, 'archivo', 'archivos')} "
                f"en {ultimo.get('raiz') or 'la carpeta original'} vuelven a su lugar.",
                parent=self.root):
            return
        self._deshacer(controlador.deshacer_ultimo)

    def deshacer_id(self, ident: str) -> None:
        self._deshacer(lambda: controlador.deshacer_por_id(ident))

    def _deshacer(self, tarea: Callable[[], Any]) -> None:
        self._ejecutar(tarea, self._terminar_deshacer, "Deshaciendo…")

    def _terminar_deshacer(self, res: Optional[controlador.ResultadoDeshacer]) -> None:
        self.limpiar_mensajes()
        self._invalidar()
        if res is None:
            self.mensaje("No hay operaciones para deshacer.", "aviso")
            self._estado("No hay operaciones para deshacer.")
        else:
            for d in res.detalles():
                self.mensaje(d, "aviso")
            self.mensaje(res.mensaje(), "ok" if not (res.saltados or res.fallos) else "aviso")
            self._estado(res.mensaje())
        self._refrescar_historial()

    # ----------------------------------------------------------------- historial

    def abrir_historial(self) -> None:
        if self._ventana_historial is not None and self._ventana_historial.existe():
            self._ventana_historial.top.lift()
            self._ventana_historial.recargar()
            return
        self._ventana_historial = VentanaHistorial(self)

    def _refrescar_historial(self) -> None:
        if self._ventana_historial is not None and self._ventana_historial.existe():
            self._ventana_historial.recargar()


class VentanaHistorial:
    """Ventana secundaria con las operaciones aplicadas."""

    def __init__(self, app: App) -> None:
        self.app = app
        top = self.top = tk.Toplevel(app.root)
        top.title("Historial de operaciones")
        top.geometry("720x380")
        top.minsize(520, 260)
        top.transient(app.root)
        top.columnconfigure(0, weight=1)
        top.rowconfigure(0, weight=1)

        marco = ttk.Frame(top, padding=12)
        marco.grid(row=0, column=0, sticky="nsew")
        marco.columnconfigure(0, weight=1)
        marco.rowconfigure(0, weight=1)
        cols = ("fecha", "carpeta", "cantidad", "estado")
        self.tabla = ttk.Treeview(marco, columns=cols, show="headings", selectmode="browse")
        for c, t, w, a in (("fecha", "Fecha", 130, "w"), ("carpeta", "Carpeta", 330, "w"),
                           ("cantidad", "Archivos", 70, "e"), ("estado", "Estado", 90, "w")):
            self.tabla.heading(c, text=t, anchor=a)
            self.tabla.column(c, width=w, anchor=a, stretch=c == "carpeta")
        self.tabla.grid(row=0, column=0, sticky="nsew")
        sb = ttk.Scrollbar(marco, orient="vertical", command=self.tabla.yview)
        sb.grid(row=0, column=1, sticky="ns")
        self.tabla.configure(yscrollcommand=sb.set)

        botones = ttk.Frame(marco)
        botones.grid(row=1, column=0, columnspan=2, sticky="ew", pady=(10, 0))
        botones.columnconfigure(0, weight=1)
        self.btn_deshacer = ttk.Button(botones, text="Deshacer seleccionada",
                                       command=self.deshacer_seleccionada)
        self.btn_deshacer.grid(row=0, column=1, padx=(0, 8))
        ttk.Button(botones, text="Cerrar", command=top.destroy).grid(row=0, column=2)
        self.recargar()

    def existe(self) -> bool:
        try:
            return bool(self.top.winfo_exists())
        except tk.TclError:
            return False

    def recargar(self) -> None:
        self.tabla.delete(*self.tabla.get_children())
        for f in controlador.filas_historial():
            cantidad = "-" if f.estado == "Deshecha" and not f.cantidad else f.cantidad
            self.tabla.insert("", "end", iid=f.id,
                              values=(f.fecha, f.carpeta, cantidad, f.estado))

    def deshacer_seleccionada(self) -> None:
        sel = self.tabla.selection()
        if not sel:
            messagebox.showinfo(TITULO, "Elegí una operación de la lista.", parent=self.top)
            return
        if self.tabla.set(sel[0], "estado") == "Deshecha":
            messagebox.showinfo(TITULO, "Esa operación ya fue deshecha.", parent=self.top)
            return
        if self.app.ocupado:
            return
        if not messagebox.askyesno(TITULO, "¿Deshacer la operación seleccionada?", parent=self.top):
            return
        self.app.deshacer_id(sel[0])


def main() -> int:
    """Abre la ventana principal. Devuelve 1 si no hay entorno gráfico."""
    if sys.platform == "win32":
        try:  # nitidez en pantallas de alta densidad
            import ctypes
            ctypes.windll.shcore.SetProcessDpiAwareness(1)
        except Exception:
            pass
    try:
        root = tk.Tk()
    except tk.TclError as e:
        print(f"No se pudo abrir la ventana ({e}). ¿Hay un entorno gráfico disponible?",
              file=sys.stderr)
        return 1
    App(root)
    root.mainloop()
    return 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
