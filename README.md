# Lienzo

Editor de diagramas y pizarra escrito en Rust con [egui](https://github.com/emilk/egui)/eframe.
El mismo código corre como **app de escritorio** (Windows, macOS, Linux) y en el **navegador** (WebAssembly).

## Qué hace (MVP)

- Lienzo infinito con grilla, desplazamiento y zoom centrado en el cursor.
- Formas: rectángulo, rectángulo redondeado, elipse, rombo de decisión y texto libre.
- Texto dentro de cualquier forma (doble clic o Enter para editar).
- Conectores con flecha y etiqueta que siguen a las formas al moverlas.
- Selección simple, múltiple (Shift) y por recuadro; mover, redimensionar desde las esquinas, ajustar a la grilla.
- Panel de propiedades: colores, grosor, tamaño de letra, posición y tamaño, orden (frente/fondo).
- Deshacer/rehacer, duplicar, eliminar.
- Guardar y abrir diagramas como `.json`; exportar a `.svg`.
- Autoguardado del último diagrama entre sesiones.

## Correr en escritorio

```sh
cargo run --release
```

En Linux hacen falta: `libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libgtk-3-dev`.

## Correr en el navegador

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve --open
```

`trunk build --release` deja el sitio estático en `dist/`.
En la web, *Guardar* y *Exportar* descargan el archivo; para abrir un diagrama usá **Archivo → Ver / pegar JSON**.

## Atajos

| Acción | Tecla |
| --- | --- |
| Seleccionar / Rectángulo / Redondeado / Elipse / Rombo / Texto / Conector | V / R / U / O / D / T / C |
| Editar texto de la forma seleccionada | Enter o doble clic |
| Eliminar | Supr / Retroceso |
| Deshacer / Rehacer | Ctrl+Z / Ctrl+Shift+Z (o Ctrl+Y) |
| Duplicar / Seleccionar todo | Ctrl+D / Ctrl+A |
| Guardar / Guardar como / Abrir | Ctrl+S / Ctrl+Shift+S / Ctrl+O |
| Mover selección | Flechas (Shift = paso de grilla) |
| Zoom 100 % / Encuadrar todo | Ctrl+0 / Ctrl+1 |
| Mover la vista | Rueda, Espacio + arrastrar, o botón medio |
| Zoom | Ctrl + rueda, o pellizco en trackpad |

## Estructura

```
src/
  main.rs      arranque en escritorio y web
  app.rs       interfaz: menús, herramientas, panel de propiedades, lienzo e interacción
  model.rs     documento, formas y conectores (sin dependencia de egui) + JSON
  view.rs      cámara: conversión mundo ↔ pantalla, zoom y encuadre
  history.rs   deshacer/rehacer por instantáneas
  export.rs    exportación a SVG
  platform.rs  archivos: diálogos nativos o descarga en el navegador
```

## Próximos pasos posibles

- Exportar PNG, abrir archivos desde el navegador.
- Conectores en codo y puntos de anclaje elegibles.
- Varias páginas por documento, biblioteca de formas (UML, BPMN, red).
- Colaboración en tiempo real (CRDT) con un servidor en Rust.
