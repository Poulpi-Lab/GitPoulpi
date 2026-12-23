[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · **Español** · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop es GitPoulpi en su propia ventana nativa. No es un producto
aparte: tiene las mismas funciones, los mismos nombres, la misma paleta de
comandos y los mismos atajos que la interfaz de terminal, y habla con el mismo
proceso en segundo plano por sesión, así que un cambio hecho desde la ventana de
escritorio, la interfaz de terminal, la CLI o un agente de IA (MCP) aparece al
instante en los demás.

Todo lo demás de esta documentación se aplica también a la ventana de
escritorio. Esta página solo recoge lo que le es propio: cómo obtenerla, dónde
están sus ajustes, las convenciones de escritorio que añade y las pocas
funciones del terminal que deja fuera. Donde un gesto o una pantalla difiere de
verdad, las demás páginas llevan una breve nota **Escritorio** que enlaza aquí.

## Lo que añade a la interfaz de terminal

![La ventana de escritorio con un repositorio: la barra lateral Refs, el grafo de commits y los cambios de trabajo con el formulario de commit](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/es/desktop-main.png)

La ventana conserva la disposición de la interfaz de terminal (pestañas, barra
de herramientas, barra lateral Refs, Log, panel derecho, barra de estado) y
todos sus comandos, y añade las convenciones de una aplicación de escritorio:

- **Una barra de menús**: Archivo, Editar, Ver, Repositorio, Rama, Git,
  Alojamiento, Herramientas y Ayuda. Cada elemento es un comando de la paleta,
  con su atajo a la derecha; los comandos de un grupo están en un submenú que se
  abre a su lado. Un elemento que no se puede ejecutar en ese momento aparece
  atenuado, y dejar el puntero sobre él indica el motivo. Por defecto la barra
  está oculta hasta que pulsas `Alt` o `F10`; `Alt` + la letra subrayada abre un
  menú directamente. **Ajustes > Apariencia > Barra de menús** la mantiene
  siempre visible, o no la muestra nunca. La columna de atajos solo muestra
  combinaciones de teclas: un comando al que solo se llega desde un sitio (una
  tecla de la pestaña de gestión, un doble clic) no muestra ninguna, y dejar el
  puntero sobre él indica dónde.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` y `Ctrl+0` (también en el teclado
  numérico) escalan el texto de toda la ventana; el menú Ver y la paleta tienen
  las mismas filas. **Ajustes > Apariencia > Zoom (%)** lo fija entre 50 y 300.
- **El ratón en todas partes**, con las formas de puntero del sistema: una mano
  sobre los controles, una barra en I donde arrastrar selecciona texto, formas
  de cambio de tamaño sobre los divisores y los bordes de columna. Nada depende
  del soporte de un terminal.
- **Arrastrar y soltar**: refs sobre refs, archivos entre las listas Unstaged y
  Staged, filas del plan de rebase y de las listas de Ajustes, tarjetas del
  tablero entre columnas. Lo que arrastras sigue al puntero como una copia
  atenuada de sí mismo: la misma píldora de ref, fila, pestaña o cabecera de
  columna.
- **Diálogos que se mueven y redimensionan**: arrastra un diálogo por su barra
  de título, redimensiona los más grandes por cualquiera de sus cuatro bordes y
  sus cuatro esquinas, y haz doble clic en la barra de título para devolver un
  diálogo a su propio tamaño y lugar. El equivalente de teclado es el mismo que
  en la interfaz de terminal (`Ctrl+N` y luego `m`). Consulta
  [Mover y redimensionar diálogos](mouse-and-gestures.md#mover-y-redimensionar-diálogos).
- **Selección de texto** con el ratón en el diff, en el mensaje de commit de
  los detalles del commit y en el editor, copiada al portapapeles del sistema
  con `Ctrl+C` (o `y` en el diff).
- **Los botones de la ventana en la barra de título**: minimizar, maximizar y
  cerrar, y un botón **Paleta** justo a la izquierda de Búsqueda global que abre
  la paleta de comandos (`Ctrl+P`); la fila de pestañas conserva su lista de
  pestañas `…` pero no tiene botón `⌘`.
- **Sus propias fuentes**: las fuentes de la interfaz y monoespaciada vienen
  integradas en el programa, así que no hace falta ninguna Nerd Font ni fuente
  de emoji para los iconos. Cinco partes de la ventana (interfaz, Log, barra
  lateral, detalles, código) pueden tener cada una su propia familia, tamaño y
  grosor.
- **Imágenes dibujadas por la ventana**: el grafo de commits, los avatares de
  autor y la vista de imagen no necesitan ningún protocolo gráfico de terminal.

![La barra de menús mostrada con F10, con el menú Git abierto: cada elemento con su atajo y los que no se pueden ejecutar ahora atenuados](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/es/desktop-menu-bar.png)

Se mantiene el mismo diseño centrado en el teclado: `?` lista todas las teclas,
`Ctrl+P` encuentra todos los comandos y `Ctrl+,` abre los Ajustes.

![La paleta de comandos filtrada por «stage»](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/es/desktop-palette.png)

## Cómo obtenerla

Cada versión distribuye GitPoulpi Desktop junto al producto de terminal, con
el mismo número de versión: un archivo de versión por sistema (Windows x86_64,
Linux x86_64, macOS en Apple silicon e Intel), un instalador de Windows y un
MSI, `install.sh --product desktop` para Linux y macOS, y el paquete
`gitpoulpi-desktop` para Chocolatey, Scoop, apt y Homebrew (un cask),
`GitPoulpi.GitPoulpiDesktop` para winget y `gitpoulpi-desktop-bin` en el AUR.
La tabla y los pasos están en [Instalación](installation.md#gitpoulpi-desktop).
Cada uno de ellos instala la ventana con su propia copia del programa
`gitpoulpi`, junto a una instalación de terminal (nunca encima de ella), y se
actualiza por su propio canal como el producto de terminal (consulta
[Actualizaciones](updates.md)).

Necesitas lo mismo que la interfaz de terminal (un `git` del sistema 2.34 o
más reciente, consulta [Qué necesitas](installation.md#qué-necesitas)), salvo
el terminal y la Nerd Font.

### Desde crates.io

Con una toolchain de Rust estable y reciente:

```
cargo install --locked gitpoulpi-desktop
```

Esto compila el programa `gitpoulpi-desktop` en la carpeta `bin` de Cargo. No
necesita nada a su lado: la ventana arranca ella misma su proceso en segundo
plano. Los lanzadores de la interfaz de terminal de sus Ajustes buscan
`gitpoulpi` en la misma carpeta; `cargo install --locked gitpoulpi-cli` lo pone
ahí. En Linux, la compilación necesita los archivos de desarrollo de xcb y
xkbcommon (Debian y Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev
libwayland-dev libvulkan-dev libfontconfig-dev`). Para actualizar, vuelve a
ejecutar el mismo comando; el panel de actualizaciones lo muestra cuando sale
una versión nueva.

### Compilarla desde el código fuente

También necesitas una toolchain de Rust estable y reciente. Luego, desde un
clon del repositorio:

```
cd desktop
cargo build --release
```

El programa es `desktop/target/release/gitpoulpi-desktop` (`.exe` en Windows).
Desde la raíz del clon, `./build-desktop.sh` (Windows: `build-desktop`) hace lo
mismo y muestra su tamaño; `build-desktop-opti` y `build-desktop-custom` generan
las compilaciones optimizada y personalizada (consulta
[Compilaciones personalizadas](custom-builds.md#la-ventana-de-escritorio)).
La primera compilación construye el toolkit de la interfaz gráfica y tarda varios
minutos. El código de escritorio tiene su propio workspace de Cargo en
`desktop/`, así que no forma parte de la compilación de la carpeta raíz. Un
programa compilado desde el código fuente no se actualiza solo (consulta
[Actualizaciones](updates.md)).

## Primer arranque

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (o `--repo PATH`, la forma de la interfaz de terminal) es un
  repositorio o una carpeta dentro de uno; sin él, la carpeta actual. La
  pestaña que se abre sigue las mismas reglas que en la interfaz de terminal
  (los ajustes **Pestaña de arranque** de
  [Ajustes > General](settings.md#general)).
- Una sola ventana: arrancar de nuevo el escritorio mientras una de sus
  ventanas está abierta (desde un terminal, un alias de comando o un acceso
  directo) abre la carpeta como pestaña de esa ventana, muestra la pestaña si
  la carpeta ya está abierta, trae la ventana al frente y termina. Un arranque
  desde un acceso directo, o desde una carpeta fuera de cualquier repositorio,
  solo trae la ventana al frente. **Reutilizar la ventana abierta**
  (Ajustes > Lanzador, [`ui.reuse_window`](desktop-toml.md#ui-en-desktoptoml),
  activado por defecto) lo desactiva: cada arranque abre entonces su propia
  ventana.
- `-a`, `--add [PATH]` abre PATH (por defecto, la carpeta actual) como pestaña
  de la ventana abierta aunque **Reutilizar la ventana abierta** esté
  desactivado; si no hay ninguna ventana abierta, arranca una en esa carpeta.
  `--no-raise` deja la ventana donde está, `--new-window` abre una ventana
  propia esa vez.
- `-s`, `--session NAME` se une a otra sesión con nombre, igual que `--session`
  en la CLI (consulta la [Referencia de la CLI](cli-reference.md)); con una de
  las opciones anteriores, solo se usa una ventana de esa sesión.
- `--theme`, `--lane-theme` y `--lang` sustituyen el tema, la paleta de colores
  del grafo y el idioma solo para esa ejecución. `-h` muestra las opciones,
  `-V` la versión; una opción desconocida se rechaza mostrando la lista.
- `--shortcut install|remove [launcher|desktop|startmenu]` crea o elimina el
  acceso directo de la ventana, exactamente como **Ajustes > Lanzador**, y
  termina sin abrir ninguna ventana. Los instaladores lo usan; `launcher` (el
  valor por defecto) es el menú de aplicaciones, el menú Inicio o Aplicaciones.
- En macOS, abrir el paquete `GitPoulpi Desktop.app` desde el Finder o el Dock
  cuenta como un inicio desde un acceso directo (`--launcher`).

En Windows la ventana pasa al frente. En Linux pide al entorno de escritorio
que la traiga al frente; según el escritorio, pasa al frente o solo se marca
como que requiere atención. Solo se usan ventanas del escritorio: una interfaz
de terminal abierta nunca recibe la pestaña.

La ventana de escritorio no necesita ningún otro programa de GitPoulpi: arranca
ella misma el proceso en segundo plano de la sesión cuando no hay ninguno en
marcha. El escritorio y la interfaz de terminal son dos programas distintos,
cada uno con sus propios procesos en segundo plano, así que ninguno encuentra,
trae al frente ni detiene al otro, aunque ambos vengan de una misma instalación
o de una misma copia del código fuente. Una CLI `gitpoulpi` o un agente de IA
arrancado desde la ventana de escritorio (un terminal o un agente que ella
abre) se une a la sesión del escritorio, así que lo que hace el agente aparece
en la ventana; arrancados en otro sitio, trabajan con las sesiones de la
interfaz de terminal.

## La entrada del lanzador

**Ajustes > Lanzador** funciona como en la interfaz de terminal (consulta
[Ajustes](settings.md#lanzador)), con una diferencia: los accesos directos
creados desde la ventana de escritorio arrancan la ventana de escritorio.
**Lanzador: Crear acceso directo** y **Lanzador: Crear acceso directo del
escritorio** escriben la entrada propia del programa de escritorio, llamada
`GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` para un programa compilado desde
un clon del código fuente, con un número detrás cuando otra instalación ya tiene
ese nombre; la fila **Nombre del lanzador** de **Ajustes > Lanzador** la
renombra), en el lanzador de aplicaciones o el menú Inicio y en el Escritorio.
La entrada ejecuta `gitpoulpi-desktop --launcher` directamente, sin terminal,
así que se le aplica **Pestaña de arranque desde el lanzador**. Sus archivos
tienen nombres propios, de modo que los accesos directos de la interfaz de
terminal nunca se tocan. En Linux la entrada lleva la clase de la ventana
(`gitpoulpi-desktop`), así que un dock agrupa la ventana bajo ella. Igual que la
de la interfaz de terminal, la entrada sigue por sí sola a un programa movido o
a un nuevo color del pulpo, en cada arranque. El programa de escritorio tiene su
propio color del pulpo: la fila **Color del pulpo** de sus Ajustes y su ventana
Acerca de lo cambian (`desktop_logo_color`), y ni el color de la interfaz de
terminal ni el del escritorio cambian nunca el otro.

Los alias de comando, la entrada del PATH y el menú **Abrir en GitPoulpi** del
gestor de archivos son propios de la instalación y arrancan la interfaz de
terminal, igual que desde los Ajustes de la interfaz de terminal.

## Ajustes: un archivo compartido y un archivo por interfaz

La ventana de escritorio abre la misma pantalla de Ajustes que la interfaz de
terminal (mismas páginas, nombres, búsqueda y filas de la paleta) y escribe en
tres archivos de la misma carpeta de configuración:

| Archivo | Contiene | Lo escribe |
|---|---|---|
| `config.toml` | Todo lo común: repositorios, cuentas e integraciones, comportamiento de git, IA, MCP, actualizaciones, instalaciones, herramientas externas. | Las dos interfaces, la CLI. |
| `tui.toml` | Los ajustes de interfaz de la interfaz de terminal y sus `[keybindings]`. | Solo la interfaz de terminal. |
| [`desktop.toml`](desktop-toml.md) | Los ajustes de interfaz de la ventana de escritorio y sus `[keybindings]`. | Solo la ventana de escritorio. |

Un ajuste de interfaz (idioma, tema, colores del grafo, disposición, columnas,
visualización de diffs e imágenes, fechas, atajos de teclado...) tiene por
tanto **un valor por interfaz**: cambiar el tema en la ventana de escritorio no
cambia el de la interfaz de terminal, y viceversa. La clasificación de cada
clave está en `KEY_HOME` de `crates/gitpoulpi-config/src/split.rs`.

- **Un primer arranque usa los valores por defecto integrados.** `desktop.toml`
  no se copia de `tui.toml`: sin el archivo, la ventana arranca con el idioma
  **Auto** y el tema **Sistema** (`DesktopUiConfig::default()` en
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, que toma cada valor por
  defecto compartido de `UiConfig::default()` en
  `crates/gitpoulpi-config/src/schema/ui.rs`). Un valor por defecto difiere del
  de la interfaz de terminal: **Avatares de autor**
  ([`ui.avatars`](desktop-toml.md#ui-en-desktoptoml)) vale **grafo** (en la
  interfaz de terminal está desactivado). Un valor explícito en el archivo
  manda.
- **Terminal (16 colors) se queda en la interfaz de terminal.** Ese tema
  (`terminal`) usa solo los 16 colores propios del terminal y no se lee bien en
  una ventana: la ventana de escritorio no lo lista, y
  `gitpoulpi config set desktop.ui.theme terminal` lo rechaza. Un
  `desktop.toml` o un `--theme` que todavía lo nombra recibe el tema por
  defecto **Sistema**; el archivo se deja tal cual.
- **Los cambios hechos desde otro sitio se aplican en menos de un segundo**:
  un editor de texto, la CLI u otra ventana.
- **Desde la CLI**, las claves de escritorio son `desktop.ui.<clave>`:
  `gitpoulpi config set desktop.ui.theme nord` escribe `desktop.toml`, y
  `gitpoulpi config path` muestra su ruta como `desktop_file`. La variable
  `GITPOULPI_DESKTOP_UI_<KEY>` sustituye una clave durante una ejecución, como
  `GITPOULPI_UI_<KEY>` para la interfaz de terminal.
- **Atajos de teclado**: **Ajustes > Teclado y ratón** edita la tabla
  [`[keybindings]`](desktop-toml.md#keybindings) de `desktop.toml`, con la misma
  sintaxis y las mismas reglas que la de la interfaz de terminal (consulta
  [Atajos de teclado](keybindings.md#reasignar-atajos)).
- `GITPOULPI_CONFIG_DIR` apunta la ventana a otra carpeta de configuración,
  como para cualquier programa de GitPoulpi.

### Ajustes que solo tiene la ventana de escritorio

- **Barra de menús** (Ajustes > Apariencia): Siempre visible, Al pulsar Alt (por
  defecto: oculta hasta `Alt` o `F10`) o Nunca (la paleta de comandos sigue
  llegando a todos los comandos). Clave:
  [`ui.menu_bar`](desktop-toml.md#barra-de-menús-y-zoom).
- **Zoom (%)** (Ajustes > Apariencia): el zoom de toda la ventana, de 50 a 300.
  Clave: [`ui.zoom_percent`](desktop-toml.md#barra-de-menús-y-zoom).
- **Fuentes** (Ajustes > Apariencia): una familia, un tamaño y un grosor para
  cada una de las partes interfaz, Log, barra lateral, detalles y código.
  Claves: [`ui.font_<area>_*`](desktop-toml.md#fuentes).
- **Texto chino, japonés y coreano**: en estos tres idiomas la ventana dibuja
  los caracteres y su puntuación con una sola fuente de la región correcta, la
  primera instalada entre las habituales del sistema (Microsoft YaHei, PingFang
  SC o Noto Sans CJK SC para el chino, por ejemplo). Una fuente elegida en
  **Fuentes** siempre va primero. Para cada uno de estos idiomas GitPoulpi
  ofrece además una fuente que lo muestra bien: Noto Sans SC (8 MB), Noto Sans
  JP (5 MB) o Noto Sans KR (5 MB), de `raw.githubusercontent.com` (proyecto
  Noto CJK, SIL Open Font License). Es opcional. Una franja sobre el Log la
  ofrece una sola vez, como recomendación si no hay ninguna fuente adecuada
  instalada; no se descarga nada sin tu clic, y **No, gracias** se recuerda.
  **Detalles...** abre la explicación completa en Ajustes. Una vez descargada,
  va antes que las fuentes del sistema. Solo la usa GitPoulpi: no se instala en
  el sistema. En Windows y macOS dibuja también las letras latinas de la
  interfaz, y el código conserva las fuentes del sistema. **Ajustes >
  Apariencia > Fuentes** y las filas `Fuentes:` de la paleta de comandos
  permiten descargar la fuente más tarde o quitarla. El archivo se comprueba
  antes de usarlo y se guarda con su licencia en
  `~/.local/share/gitpoulpi/fonts` (Linux), `%APPDATA%\GitPoulpi\data\fonts`
  (Windows) o `~/Library/Application Support/GitPoulpi/fonts` (macOS). En un
  equipo sin red, pon ahí el mismo archivo, de la [versión Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  con su propio nombre (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` o
  `NotoSansKR-Regular.otf`), y reinicia la ventana.
- **Espaciado de filas** y **Tamaño de los círculos del grafo** (Ajustes > Log y
  grafo): el espacio entre dos filas del Log y el tamaño de los círculos del
  grafo. Claves:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#aspecto-del-log).
- **Aspecto de cada commit de merge** (Ajustes > Log y grafo): cómo dibuja el
  grafo un commit de merge: Punto con anillo (un punto pequeño rodeado por un
  anillo), Punto relleno (predeterminado, un punto relleno del color de su
  línea, algo mayor que los círculos pequeños) o Avatar (la imagen del autor,
  como en el resto de commits, solo si **Avatares de autor** está en graph o grafo y autor; si
  no, el punto relleno). El resto de commits no sigue este ajuste: solo
  **Avatares de autor** decide si muestran la imagen de su autor. Clave:
  [`ui.log_node_style`](desktop-toml.md#aspecto-del-log).
- **Aspecto de cada commit** (Ajustes > Log y grafo): cómo dibuja el grafo un
  commit sin avatar, es decir, todos los commits salvo los de merge mientras
  **Avatares de autor** no esté en graph ni en grafo y autor: Anillo
  (predeterminado, un anillo pequeño y hueco), Punto relleno (un punto pequeño
  relleno del color de su línea, tan ancho como el anillo) o Punto con anillo
  (un punto pequeño rodeado por un anillo). Con **Avatares de autor** en graph o
  grafo y autor, los commits muestran en su lugar la imagen de su autor; los
  commits de merge siguen **Aspecto de cada commit de merge**. Clave:
  [`ui.log_commit_style`](desktop-toml.md#aspecto-del-log).

![Ajustes > Apariencia en la ventana de escritorio, con las filas Barra de menús y Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/es/desktop-settings.png)

La ventana también recuerda, en `[ui]` de `desktop.toml`, lo que ajustas
arrastrando: el
[tamaño y la posición de la ventana, si está maximizada, y si la barra lateral Refs y el panel derecho se muestran y con qué anchura](desktop-toml.md#ventana-y-paneles),
y las
[anchuras de las columnas del Log y la columna de commits junto a un diff](desktop-toml.md#columnas-del-log-y-columna-de-commits).
Las anchuras de las columnas del Log también pueden guardarse
[por repositorio](desktop-toml.md#repospath). Un valor fuera de rango en el
archivo se devuelve a su rango. Cada clave, su valor por defecto y su rango:
[Referencia de `desktop.toml`](desktop-toml.md).

### Ajustes que la ventana de escritorio no muestra

Estos ajustes solo existen por lo que es un terminal, así que los Ajustes de
escritorio los dejan fuera (`offered_to()` en
`crates/gitpoulpi-app/src/settings/rows.rs`, a partir de
`TERMINAL_ONLY_SETTINGS` en `crates/gitpoulpi-app/src/surface.rs` y de las
claves exclusivas de `tui.toml` de `KEY_HOME`). [Ajustes](settings.md) marca
cada uno de ellos con *(solo interfaz de terminal)*.

| Página | Ajustes |
|---|---|
| Lanzador | Terminal de los accesos directos, Reabrir en ese terminal con doble clic |
| Agentes y MCP | Abrir una ventana para agentes, Comando de lanzamiento (custom) |
| Apariencia | Cursor de texto, Profundidad de color |
| Log y grafo | Renderizador del grafo, Protocolo de imagen, Redimensionado de columnas |
| Diff y editor | Ancho de las anotaciones del blame, Editor de merge: lado a lado desde (columnas) |
| Abrir en | Seguir la carpeta de la pestaña activa |
| Imágenes | Sin protocolo de imagen |
| Teclado y ratón | Protocolo de teclado de Kitty, Ratón activado, Líneas de la rueda del ratón |

**Redimensionado de columnas** solo elige cómo se agarra el borde de una
columna. La ventana de escritorio también redimensiona arrastrando las columnas
del Log, del Radar y de la columna de commits, siempre con el agarre **line**.

Como todas las filas de la pestaña **General** de **Teclado y ratón** son
ajustes de terminal, la ventana de escritorio no muestra esa pestaña: la página
se abre directamente en sus **Atajos de teclado**. Lo mismo vale para cualquier
pestaña de Ajustes sin filas.

## Lo que se queda en la interfaz de terminal

Unos pocos comandos solo tienen sentido en un terminal y no están en la ventana
de escritorio, ni en sus menús ni en su paleta:

- **Desplazar un panel lateralmente** (`Alt+Left` / `Alt+Right` en la barra
  lateral Refs, los detalles del commit, los archivos cambiados y los cambios de
  trabajo, y **Ver: Desplazar el panel a la izquierda/derecha**): los paneles de
  escritorio acortan los nombres largos con puntos suspensivos y, en su lugar,
  se redimensionan arrastrando su divisor.
- **Pestaña: Salir y cd aquí** y **Seguir la carpeta de la pestaña activa**:
  dejan tu shell en la carpeta del repositorio cuando GitPoulpi se cierra, y una
  ventana de escritorio no tiene ningún shell alrededor. Consulta
  [Seguir la carpeta de la pestaña activa](following-the-tab-folder.md).
- Los ajustes de terminal de la lista anterior (profundidad de color, protocolo
  de teclado, captura del ratón, protocolos de imagen y el sustituto en
  texto de las imágenes, forma del cursor de texto, el terminal que abre el
  lanzador).

Todo lo demás, desde hacer stage de líneas sueltas hasta el editor de
reescritura del historial, el editor de merge, las revisiones, el Radar y la
ayuda de IA, está en ambas.

Un rechazo que propone acciones en su lugar (consulta [Acciones propuestas en
lugar de rechazos](log-and-history.md#acciones-propuestas-en-lugar-de-rechazos))
abre su menú en el botón **Push**, como en la interfaz de terminal. *Crear una
rama aquí...* y *Elegir otro nombre...* piden el nombre en un pequeño diálogo.

![El diff de un archivo sin preparar, con los botones Stage hunk y Descartar hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/es/desktop-diff.png)

## Gestos que difieren

Las reglas del ratón de [Ratón y gestos](mouse-and-gestures.md) se mantienen,
con estas diferencias:

- **Las listas desplegables de Ajustes eligen con un solo clic**: un clic en
  una entrada la elige y cierra la lista, también en las listas desplegables
  que tienen un campo de búsqueda.
- **El puntero siempre cambia de forma**: no hace falta soporte del terminal
  (las formas de puntero de la interfaz de terminal dependen del terminal,
  consulta
  [Forma del puntero del ratón](mouse-and-gestures.md#forma-del-puntero-del-ratón)).
- **Copiar va directamente al portapapeles del sistema**; la secuencia de
  portapapeles del terminal (OSC 52) y sus límites por SSH no se aplican.
- **Los nombres largos se acortan, no se desplazan**: donde la interfaz de
  terminal desplaza un panel lateralmente, arrastra el divisor del panel para
  ver más.
- **La escritura pasa por la entrada de texto del sistema**, así que las teclas
  muertas y la composición de los métodos de entrada funcionan en el editor.
- **`Alt` y `F10`** muestran la barra de menús mientras está oculta. Una
  pulsación breve de `Alt` lleva el teclado a la barra: las flechas se mueven
  por ella, `Down` o `Enter` abre un menú, y `Esc` o un clic en otro sitio la
  vuelve a ocultar. Con la barra de menús en Nunca no hacen nada.

## Desarrolladores

Cómo se compila, ejecuta y prueba la ventana de escritorio está en
[`desktop/README.md`](../../../desktop/README.md); la decisión de diseño es el
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
