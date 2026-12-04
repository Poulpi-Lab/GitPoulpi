[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · **Español** · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Referencia de `desktop.toml`

Todas las claves de `desktop.toml`, su valor por defecto y lo que hacen: los ajustes de interfaz de [GitPoulpi Desktop](../desktop.md). Dónde está el archivo y cómo se elige un valor: [Referencia de configuración](config-reference.md). Los ajustes comunes están en [`config.toml`](config-toml.md); la interfaz de terminal guarda su propia copia de los ajustes de interfaz en [`tui.toml`](tui-toml.md).

Solo la ventana de escritorio escribe este archivo. Sin él, la ventana arranca con los valores por defecto integrados: el archivo nunca se copia de `tui.toml`. Desde la CLI las claves son `desktop.ui.<clave>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` muestra el archivo como `desktop_file` y la variable `GITPOULPI_DESKTOP_UI_<CLAVE>` sustituye una clave durante una ejecución. Un cambio hecho desde fuera (un editor de texto, la CLI) se aplica en menos de un segundo.

En las tablas, **Reinicio** significa que el valor se lee al arrancar; todo lo demás
se aplica al instante (o en la siguiente actualización, fetch o al cerrar Ajustes).

## `[ui]` en `desktop.toml`

Estas claves tienen los mismos nombres, valores y significado que en `tui.toml`, y los mismos valores por defecto salvo `ui.avatars`. Cada interfaz guarda su propio valor.

**Log y grafo**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.theme` | `"system"` | El tema de color: un slug integrado (`gitpoulpi theme list` los lista todos), el slug de un archivo de `<config>/themes/`, o `system` (GitPoulpi Dark o Light según la apariencia del sistema, que sigue al instante). Ver [Temas](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta de carriles: `theme` (seguir el tema) o cualquier nombre de paleta de carriles. |
| `ui.graph_lane_background` | `"off"` | `off` o `row_tint` (una franja tenue del color del carril detrás del grafo, más una barra en su borde). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (solo con `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` y `right` dibujan una columna. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: dónde se colocan los botones a lo largo de la barra de herramientas. |
| `ui.toolbar_pr_pinned` | `true` | El botón de pull request queda fijado al extremo de la barra de herramientas; `false` lo deja fluir con los demás botones. |
| `ui.statusbar_position` | `"bottom"` | `top` (encima de las pestañas de repositorio) o `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` o `left` (una columna en el borde izquierdo). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: un diálogo que has movido o redimensionado conserva su sitio hasta que GitPoulpi se cierra (por defecto), en disco para el próximo inicio, o nunca. |
| `ui.graph_show_stashes` | `true` | Una fila por stash en el Log. |
| `ui.ref_connector` | `true` | Una línea fina desde la etiqueta de una ref hasta su commit. |
| `ui.column_resize` | `"line"` | Cómo se agarra el borde de una columna en el Log, el Radar y la columna de commits: `line` (una línea marca el borde en toda la altura y arrastrar en cualquier punto de ella cambia el ancho) o `header` (arrastrar solo desde la cabecera). |
| `ui.ref_tree` | `true` | Agrupa ramas y tags por `/` en carpetas en la barra lateral Refs. |
| `ui.tree_folders_first` | `true` | En la vista de árbol de los paneles de archivos, una carpeta lista sus subcarpetas antes que sus archivos; `false` mantiene el orden de las rutas. |
| `ui.graph_ghost_ref` | `true` | La columna Ref del Log muestra una etiqueta atenuada con la rama a la que pertenece el commit bajo el puntero, cuando ese commit no tiene ref propia. |
| `ui.reveal_on_ref_click` | `true` | Un solo clic en una ref del panel Refs desplaza el Log hasta su commit y hace parpadear la fila; la selección no se mueve. |
| `ui.log_wip_counts_in_message` | `true` | Contadores de cambios WIP en el mensaje WIP mientras la columna Cambios está oculta. |
| `ui.log_columns_layout` | `"fit"` | `fit`: cada columna visible cabe en el panel y solo `message` se adapta. `scroll`: las columnas conservan su ancho y la tabla se desplaza en horizontal cuando es más ancha que el panel. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vacío | Las columnas del Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) visibles y su orden, escritos cuando ocultas o arrastras una columna. `message` no se puede ocultar. Sus anchos están en [`ui.column_widths_px`](#columnas-del-log-y-columna-de-commits). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | vacío | Las partes de la [columna de commits](interface-tour.md#la-columna-de-commits) junto a un diff, aparte de las del Log: las partes visibles por nombre (vacío son los carriles, el mensaje, el autor y la fecha) y su orden. `message` no se puede ocultar. Sus anchos están en [`ui.commit_column_widths_px`](#columnas-del-log-y-columna-de-commits). |
| `ui.sidebar_sections_hidden` | vacío | Las secciones del panel izquierdo que has ocultado (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). El valor por defecto de un repositorio sin elección propia. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (cada repositorio guarda su elección) o `global` (todos los repositorios muestran `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | El idioma de la interfaz: `auto` (la configuración regional del sistema, si no inglés), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Al instante.** `GITPOULPI_LANG` y `--lang` lo sustituyen. |
| `ui.translate_git_terms` | `false` | `true`: el vocabulario de git del idioma elegido en lugar de las palabras inglesas. **Al instante.** |
| `ui.git_terms_english` | `false` | Solo ja, ko y zh-CN: las palabras de git en inglés en lugar de su transcripción. Sin efecto mientras `ui.translate_git_terms` sea `true`. **Al instante.** |

**Avatares** (activarlos envía un hash SHA-256 de los correos de los autores a Gravatar
y consulta tu cuenta conectada de GitHub/GitLab)

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (en el círculo del commit del grafo), `author` (en la columna Autor), `off`. El valor por defecto del escritorio es `graph`; el de la interfaz de terminal es `off`. El antiguo `ui.show_avatars` (`true`) se lee como `author` mientras falte `ui.avatars`. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generado localmente) o `initials`. |

**Visualización del diff y del editor**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` o `split`. |
| `ui.diff_hunks_only` | `true` | `false` muestra el archivo entero con los cambios en su sitio. |
| `ui.diff_show_whitespace` | `true` | Mostrar los cambios que solo afectan a espacios en blanco. |
| `ui.diff_word_wrap` | `false` | Ajustar las líneas largas del diff. |
| `ui.diff_intraline` | `true` | Pintar las palabras cambiadas de una línea cambiada con un fondo más intenso. |
| `ui.minimap` | `false` | Un minimapa junto a la barra de desplazamiento del diff y del editor. |
| `ui.input_color` | `"theme"` | Fondo de los campos de texto: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | El color `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | El compositor de commits con IA se abre con los archivos de cada propuesta `expanded` o `collapsed`. |
| `ui.blame_side` | `"right"` | En qué lado de la vista Blame va la columna de anotaciones: `right` o `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request en GitHub, merge request en GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Oculta el chip de la barra de herramientas con la última solicitud de la rama con checkout cuando ya está cerrada o fusionada; en su lugar aparece el chip atenuado «+ PR». |

Los interruptores del diff que cambias dentro de un diff se guardan aquí al instante.

**Fechas**: `ui.date_format` (`"YYYY-MM-DD"`, la columna de fecha de Blame / Historial del archivo),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, la columna Fecha del Log) y
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, los detalles del commit). Los tokens son
los de [`tui.toml`](tui-toml.md#ui-en-tuitoml). `ui.date_locale` (`"system"`, el valor
por defecto, o `"english"`) mantiene en inglés los nombres de meses y días sea cual sea
el idioma.

**Agentes y ventanas**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | La ventana acepta `ui show` / `ui propose` de los agentes. Ver [MCP y agentes](mcp-and-agents.md#mostrar-cosas-al-usuario). |
| `ui.reuse_window` | `true` | Un segundo inicio con una carpeta la abre como pestaña de la ventana ya abierta y la trae al frente. Desactivado: cada inicio abre una ventana nueva. |

**Imágenes**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.image_view` | `true` | Mostrar un archivo binario que es una imagen como imagen en la vista Diff y la vista de archivo. |
| `ui.image_view_max_mib` | `32` | Las imágenes mayores (MiB, de 1 a 1024) no se decodifican; aparece una ficha informativa en su lugar. |
| `ui.image_view_max_unit` | `"auto"` | La unidad en la que Ajustes muestra el límite: `mib`, `gib` o `auto`. Solo visualización. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom a partir del cual ampliar muestra píxeles cuadrados en lugar de suavizar: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Los paneles de antes y después comparten zoom y posición de desplazamiento. |

**Se conservan pero la ventana de escritorio no las lee**: `ui.graph_colorization`
(aceptada al cargar, nada la lee) y `ui.tab_dir_follow` (seguir la carpeta de la pestaña
requiere un shell alrededor de GitPoulpi, y una ventana de escritorio no lo tiene).

## Claves solo del escritorio

Estas claves de `[ui]` solo existen en `desktop.toml`. Los tamaños y posiciones están en
píxeles lógicos (escalan con el zoom). Un valor fuera de rango en el archivo se devuelve
a su rango al leerlo; `gitpoulpi config set desktop.ui.<clave>` lo rechaza.

### Barra de menús y zoom

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `auto`: la barra de menús está oculta hasta pulsar `Alt` o `F10`. `always`: siempre visible. Ajustes > Apariencia > **Barra de menús**. |
| `ui.zoom_percent` | `100` | El zoom de toda la ventana (escala de la interfaz y tamaño de letra), de 50 a 300. `Ctrl+Plus`, `Ctrl+Minus` y `Ctrl+0` lo cambian. Ajustes > Apariencia > **Zoom (%)**. |

### Ventana y paneles

Se escriben cuando mueves, redimensionas o maximizas la ventana, o arrastras un divisor.

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | El tamaño de la ventana, de 900 x 560 hasta 16000 x 16000. **Reinicio.** |
| `ui.window_x`, `ui.window_y` | ausentes | La esquina superior izquierda de la ventana, de -32000 a 32000. Ausentes: la coloca el gestor de ventanas. **Reinicio.** |
| `ui.window_maximized` | `false` | La ventana se abre maximizada. **Reinicio.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Si se muestran la barra lateral Refs y el panel derecho. |
| `ui.left_pane_width` | `260` | El ancho de la barra lateral Refs, de 180 a 520. |
| `ui.right_pane_width` | `380` | El ancho del panel derecho, de 280 a 760. |

### Columnas del Log y columna de commits

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | La columna Ref del Log, de 64 a 420. |
| `ui.column_widths_px.graph_w` | `180` | La columna Grafo, de 48 a 700. |
| `ui.column_widths_px.author_w` | `130` | La columna Autor, de 72 a 400. |
| `ui.column_widths_px.date_w` | `132` | La columna Fecha, de 124 a 240. |
| `ui.column_widths_px.sha_w` | `72` | La columna SHA, de 72 a 160. |
| `ui.commit_column` | `"auto"` | La columna de commits junto a una vista de diff, de archivo o de blame: `auto` (visible cuando la ventana es lo bastante ancha), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Qué lista muestra: `file` (los commits del archivo abierto) o `all` (todos los commits, con el grafo). |
| `ui.commit_column_widths_px` | vacío | Los anchos arrastrados de las partes de la columna de commits, por nombre (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), de 24 a 800; una parte omitida es automática y un nombre desconocido se descarta. |

La columna Mensaje ocupa lo que dejan las demás. `ui.column_widths_px` guarda los anchos
de un repositorio que no tiene los suyos (ver abajo).

## `[repos."<path>"]`

Lo que la ventana recuerda por repositorio, bajo la ruta del repositorio:
`column_widths_px` (las mismas cinco claves que [`ui.column_widths_px`](#columnas-del-log-y-columna-de-commits),
con los mismos límites), los anchos de columna del Log propios del repositorio. Sin ellos,
el repositorio usa `ui.column_widths_px`. No accesible con `gitpoulpi config get|set`.

## `[keybindings]`

Los atajos propios de la ventana de escritorio; Ajustes > Teclado y ratón (su pestaña
**Atajos de teclado**) los edita. La sintaxis y las reglas son las de `tui.toml`:
`[keybindings.<contexto>] <acción> = "<combinación>"`, una lista para alternativas, `[]`
para desasignar, y quitar una línea restaura los valores por defecto.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Contextos, identificadores de acciones, valores por defecto y conflictos: [Atajos de teclado](keybindings.md#reasignar-atajos).
