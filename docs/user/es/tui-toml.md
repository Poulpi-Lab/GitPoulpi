[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · **Español** · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Referencia de `tui.toml`

Todas las claves de `tui.toml`, su valor por defecto y lo que hacen: los ajustes de la interfaz de terminal. Dónde está el archivo, cómo aparece y cómo se elige un valor: [Referencia de configuración](config-reference.md). Los ajustes comunes están en [`config.toml`](config-toml.md).

En las tablas, **Reinicio** significa que el valor se lee al arrancar; todo lo demás
se aplica al instante (o en la siguiente actualización, fetch o al cerrar Ajustes).

## `[ui]` en `tui.toml`

**Log y grafo**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (una imagen donde el terminal pueda dibujarla, caracteres en los demás), `image`, `text`. **Reinicio.** |
| `ui.image_protocol` | `"auto"` | Cómo llegan las imágenes (grafo, avatares) al terminal: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = protocolo Kitty en kitty, Ghostty, iTerm2 3.7.7 o posterior y un herdr con `kitty_graphics = true`; el protocolo de iTerm2 en WezTerm y Rio (transparencia mezclada), iTerm2 anterior y mintty (fondo opaco); sixel (la columna del grafo y los avatares) en Windows Terminal, foot, Tabby, Konsole, mlterm, en tmux cuando el terminal de detrás admite sixel y en cualquier terminal cuya respuesta al arrancar nombre sixel (un xterm iniciado con `-ti vt340`, un terminal de VS Code con imágenes activadas); caracteres en zellij, screen y terminales desconocidos. En tmux, las imágenes kitty necesitan `kitty` aquí más `allow-passthrough on` ([Multiplexores](multiplexers.md)). Donde la pseudoconsola del terminal pierde o descoloca las imágenes (WezTerm 20240203, Rio y mintty en Windows) usa `ui.graph_renderer = "text"` ([Elegir un terminal](terminals.md#windows)). **Reinicio.** |
| `ui.theme` | `"system"` | El tema de color: un slug integrado (`gitpoulpi theme list` los lista todos), el slug de un archivo de `<config>/themes/`, o `system` (sigue el fondo claro u oscuro del terminal, detectado al arrancar; el antiguo valor `default` significa lo mismo). `config set` rechaza los nombres desconocidos. Ver [Temas](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta de carriles: `theme` (sigue el tema) o cualquier nombre de paleta de carriles: `gitpoulpi`, `light`, `material`, `serie`, y las paletas de los demás temas. |
| `ui.graph_lane_background` | `"off"` | `off` o `row_tint` (una banda tenue del color del carril tras el grafo, más una barra en su borde). **App: Alternar tinte de filas del grafo** (`Ctrl+N Shift+Y`) lo alterna; **App: Cambiar tema de color del grafo...** (`Ctrl+N Shift+T`) elige `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (solo con `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` y `right` dibujan una columna; una ventana de menos de 80 columnas vuelve a `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: si un diálogo que moviste o cuyo tamaño cambiaste (arrastra su barra de título o sus bordes, o `Ctrl+N m`) conserva su sitio. Un solo ajuste para todos los diálogos (cada uno conserva su propio lugar y tamaño): hasta que GitPoulpi se cierre (por defecto), en disco para el próximo arranque (todos los diálogos en el único `dialog_geometry.txt` de la carpeta de datos), o no (cada diálogo se abre en su lugar y tamaño por defecto). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: dónde se colocan los botones a lo largo de la barra (izquierda, centro, derecha de una fila; arriba, centro, abajo de una columna). |
| `ui.toolbar_pr_pinned` | `true` | El botón de pull request queda fijado en el extremo de la barra de herramientas; `false` lo deja fluir con los demás botones. |
| `ui.statusbar_position` | `"bottom"` | `top` (encima de las pestañas de repositorio) o `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (la última fila de la ventana, bajo la barra de estado) o `left` (una columna en el borde izquierdo; con menos de 80 columnas se queda arriba). |
| `ui.graph_show_stashes` | `true` | Una fila por stash en el Log. |
| `ui.ref_connector` | `true` | Una línea fina desde la etiqueta de una ref hasta su commit. |
| `ui.column_resize` | `"line"` | Cómo se agarra el límite de una columna en el Log, el Radar y la columna de commits de las vistas de diff, de archivo y de blame. `line`: cada límite es un hueco de una celda con una pequeña marca en la cabecera; mientras el puntero está sobre el límite, en la cabecera o en cualquier punto de la tabla, se dibuja una línea fina de acento sobre toda la altura y un arrastre desde cualquier punto de ella redimensiona. `header`: sin hueco ni marca; se ilumina el primer carácter de la celda de cabecera que sigue al límite y un arrastre desde ahí redimensiona (solo en la cabecera). Las teclas de dimensionado y las filas de la paleta son las mismas en ambos modos. |
| `ui.ref_tree` | `true` | Agrupa las ramas y los tags por `/` en carpetas en la barra lateral Refs (`y` lo alterna). |
| `ui.graph_ghost_ref` | `true` | La columna Ref del Log muestra una píldora tenue con el nombre de la rama (si no, la rama remota) a la que pertenece un commit bajo el puntero, cuando el commit no tiene ref propia y la columna tiene sitio; nunca un tag. Una rama eliminada se deduce del asunto del commit de merge que la fusionó y se dibuja tachada. Al pasar el puntero por la píldora se ve su tipo. |
| `ui.tree_folders_first` | `true` | En la vista de árbol de los paneles de archivos (Cambios, detalles, comparar), una carpeta lista sus subcarpetas antes que sus archivos; `false` mantiene el orden alfabético de las rutas. La lista plana no cambia (Ajustes > Log y grafo). |
| `ui.reveal_on_ref_click` | `true` | Un solo clic en una ref (rama, tag, rama remota, stash) del panel Refs desplaza el Log hasta su commit y hace parpadear la fila; la selección de commits no se mueve. |
| `ui.log_wip_counts_in_message` | `true` | Recuentos de cambios del WIP en el mensaje del WIP mientras la columna Cambios está oculta. |
| `ui.log_columns_layout` | `"fit"` | Cómo dispone el Log sus columnas. `fit`: cada columna visible cabe exactamente en el panel y solo `message` se adapta; cuando el panel es estrecho, ceden columnas enteras. `scroll`: las columnas conservan sus anchos (`message` también), ninguna cede, y la tabla se desplaza lateralmente cuando es más ancha que el panel. |
| `ui.log_column_widths_scroll` | vacío | Heredado: los anchos de columna del Log son ahora por repositorio, en su `repo-state.toml` (`[log_columns]`, mapas `fit` y `scroll`, nombre -> celdas; `scroll` puede contener `message`, `fit` nunca). Un repositorio sin ninguno guardado usa los heredados `ui.log_column_widths` / `ui.log_column_widths_scroll` si los tienes, y si no se ajusta a su contenido la primera vez que se abre. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vacío | Las columnas del Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) que se muestran y su orden, que se escriben al ocultar o arrastrar una columna; las comparten todos los repositorios. `message` no se puede ocultar. `ui.log_column_widths` es heredado (ver arriba). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | vacío | Las partes de la [columna de commits](interface-tour.md#la-columna-de-commits) junto a un diff, propias de la columna y aparte de las del Log: las partes visibles por nombre (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; vacío son carriles, mensaje, autor y fecha), su orden de izquierda a derecha con los mismos nombres (vacío es el orden que acaba de listarse; un nombre omitido sigue en ese orden) y los anchos arrastrados en celdas por parte (una parte omitida es automática), que se escriben al elegir, mover o dimensionar las partes. `message` no se puede ocultar. Un archivo de sesión escrito antes de que existieran estas claves se lee una vez en ellas. |
| `ui.sidebar_sections_hidden` | vacío | Las secciones del panel izquierdo que ocultaste (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), que se escriben desde el menú de clic derecho del panel o desde la paleta. Siempre queda visible al menos una sección existente. Es el valor predeterminado: cada repositorio puede ocultar sus propias secciones (se guardan en su archivo de estado) y esta clave se aplica a un repositorio sin elección propia; *Usar en todos los repositorios* la escribe. |
| `ui.sidebar_sections_scope` | `"repository"` | De quién es la elección de secciones del panel izquierdo: `repository` (cada repositorio conserva la suya, y `ui.sidebar_sections_hidden` es el valor predeterminado) o `global` (todos los repositorios muestran `ui.sidebar_sections_hidden`, y un cambio se escribe ahí). Cambiar de una a otra no hace perder ninguna: las elecciones por repositorio siguen en sus archivos de estado mientras `global` está activo. En Ajustes: *Secciones del panel izquierdo*. |
| `ui.language` | `"auto"` | El idioma de la interfaz: `auto` (el idioma del sistema, si no inglés), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Al instante.** `GITPOULPI_LANG` lo anula. Un idioma que no esté en esta compilación muestra inglés. **App: Cambiar idioma...** (`Ctrl+N l`) también lo fija, con vista previa en vivo. La salida de la CLI y de MCP sigue en inglés. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... siguen en inglés en todos los idiomas. `true`: el vocabulario de git del idioma elegido (en francés «remiser», «étiquette», «valider»...). **Al instante.** |
| `ui.git_terms_english` | `false` | Solo ja, ko y zh-CN: muestra las palabras de git en inglés (stage, unstage, staged, unstaged...) en lugar de su transcripción. Sin efecto mientras `ui.translate_git_terms` sea `true`. **Al instante.** |
| `ui.mouse_enabled` | `true` | `false` deja el ratón (y la selección de texto) al terminal. **Reinicio.** |
| `ui.mouse_scroll_lines` | `3` | Filas del Log por muesca de la rueda, de 1 a 20. **Reinicio.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` pide al terminal el protocolo de teclado de kitty (para que lleguen `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N`; solo en Unix, tmux nunca responde: ver [Multiplexores](multiplexers.md#tmux)); `off` nunca lo pide. **Reinicio.** |

**Avatares** (desactivados por defecto; activarlos envía un hash SHA-256 de los
correos de los autores a Gravatar, y consulta a tu cuenta conectada de GitHub/GitLab)

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (en el círculo del commit del grafo de imagen), `author` (en la columna Autor), `both` (los dos: el círculo del commit y la columna Autor), `off`. El antiguo `ui.show_avatars` (`true`) se sigue leyendo como `author` mientras `ui.avatars` no exista. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generado localmente) o `initials`. En un terminal sin protocolo de imágenes se usa siempre la insignia con iniciales. |
| `ui.author_tooltip_avatar` | `false` | `true` muestra el avatar del autor en el tooltip de la celda Autor del Log (y de la imagen en el grafo), junto al nombre y el correo; donde el terminal no puede dibujar imágenes, el avatar de reserva en su lugar. Sin efecto mientras `ui.avatars` sea `off`. |

**Diff y editor**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` o `split` (`m` en un diff). |
| `ui.diff_hunks_only` | `true` | `false` muestra el archivo entero con los cambios en su sitio (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | EB (`s`): dibuja un espacio como `·`, un tabulador como `→` y el final de línea como `¬`, en un color tenue, en las líneas del diff y de la vista Archivo. Al copiar se obtiene siempre el texto real. |
| `ui.diff_ignore_whitespace` | `false` | Ignorar espacios en blanco (el menú `⋯` de la barra del diff, `Shift+S`): una línea eliminada y la línea añadida en que se convirtió, iguales una vez quitados sus espacios en blanco, se muestran como una sola línea sin cambios, y un hunk sin otro cambio desaparece. Desactivado: se muestran los cambios solo de espacios en blanco. |
| `ui.diff_word_wrap` | `false` | Ajusta las líneas largas del diff (`w`; Ajustes > Diff y editor). |
| `ui.diff_intraline` | `true` | Pinta con un fondo más intenso las palabras cambiadas de una línea modificada (paleta `Diff: Alternar el resaltado de palabras cambiadas`; Ajustes > Diff y editor). |
| `ui.minimap` | `false` | Un minimapa junto a la barra de desplazamiento del diff y del editor (`M`). |
| `ui.text_cursor` | `"terminal"` | Dónde se muestra el punto de inserción de un campo de texto con foco: `terminal` pone ahí el cursor del propio terminal (una barra parpadeante, de modo que los ajustes de cursor del terminal y la ventana de candidatos de un método de entrada lo siguen; se oculta cuando ningún campo tiene el teclado y se restaura a tu propio estilo de cursor al salir), `drawn` dibuja el glifo de cursor propio de GitPoulpi y mantiene oculto el del terminal. Al instante. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` o `16`: con cuántos colores dibujar. `auto` es truecolor salvo en Apple Terminal (256), la consola de Linux (16) y los terminales `*-256color` sin `COLORTERM` (256). Al instante. Ver [Temas](themes.md). |
| `ui.input_color` | `"theme"` | Fondo de los campos de texto: `theme` (el propio del tema), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | El color `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | El compositor de commits con IA abre los archivos de cada propuesta `expanded` (expandidos) o `collapsed` (contraídos). |
| `ui.blame_side` | `"right"` | Qué lado de la vista Blame lleva la columna de anotaciones (avatar, autor, antigüedad, resumen): `right` (por defecto) o `left`. |
| `ui.blame_width` | `46` | Ancho de la columna de anotaciones de Blame en celdas (24 a 90). Arrastra su borde o pulsa `<` / `>` en la vista; el nuevo ancho se guarda aquí. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request en GitHub, merge request en GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Oculta el chip de la barra de herramientas con la última pull request o merge request de la rama con checkout cuando ya está cerrada o fusionada; en su lugar aparece el chip atenuado «+ PR» (crear una nueva), como si la rama no tuviera ninguna. `false`: el chip muestra siempre la última solicitud, sea cual sea su estado. |

Los interruptores del diff que cambias dentro de un diff se guardan aquí al
instante y los usan todos los diffs que abras después.

**Fechas**: `ui.date_format` (`"YYYY-MM-DD"`, la columna de fecha de Blame / Historial del archivo),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, la columna Fecha del Log) y
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, los detalles del commit, el tooltip
de la fecha y *Copiar > Fecha*). Tokens: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (día de la semana, completo / abreviado) `HH` `mm` `ss`; cualquier otra
cosa se copia tal cual. Los nombres de meses y días de la semana siguen a `ui.language`,
y un mes escrito tras un número de día va en genitivo cuando el idioma lo tiene (ruso,
ucraniano, polaco, checo). Una secuencia `D MMMM YYYY` se escribe con el año primero
en japonés, chino y coreano (`2024年3月5日`). `ui.date_locale` (`"system"`, el valor
por defecto, o `"english"`) mantiene los nombres en inglés sea cual sea el idioma.

**Agentes, terminales y la carpeta de la pestaña**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | La ventana acepta en absoluto `ui show` / `ui propose` de los agentes (Ajustes > Agentes y MCP > *Permitir que los agentes de IA controlen la vista*). Desactivado, ningún agente la alcanza. Ver [MCP y agentes](mcp-and-agents.md#mostrar-cosas-al-usuario). |
| `ui.launch` | `"off"` | Si un agente puede abrir una ventana de GitPoulpi cuando no hay ninguna abierta: `off`, un preset (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) o `custom`. |
| `ui.launch_command` | `""` | La plantilla `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. Se divide en argumentos, sin shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (la fila de pestañas ofrece *Salir y cd aquí*) o `auto` (cada salida cambia la carpeta del shell, y una pestaña nueva ejecuta la entrada *Abrir en* por defecto). Ver [Seguir la carpeta de la pestaña](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | El terminal en el que los accesos directos del escritorio (Ajustes > Lanzador) y el relanzamiento en Windows inician GitPoulpi. `auto` elige entre lo instalado (Windows: Windows Terminal, si no WezTerm, Alacritty, la consola simple; Linux: `xdg-terminal-exec`, si no el primer terminal encontrado; macOS: iTerm2, Ghostty, WezTerm o kitty si están instalados, si no Terminal), `default` es el del sistema, o bien un id de terminal como `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Solo Windows: cuando el exe se inicia con un doble clic en una consola propia, GitPoulpi se reabre en `ui.launch_terminal` y sale. Un terminal que ejecuta el exe directamente (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) también es una consola propia, pero no una ventana de consola clásica: nunca se relanza. Desactivado: se queda en esa consola. |
| `ui.reuse_window` | `true` | Un clic en un acceso directo de GitPoulpi (`gitpoulpi launch`) muestra la ventana de un GitPoulpi que ya está abierto, en lugar de iniciar otro. Desactivado: cada clic inicia una ventana nueva. |

### Imágenes

| Clave | Por defecto | Significado |
|---|---|---|
| `ui.image_view` | `true` | Muestra como imagen un archivo binario que es una imagen (PNG, JPEG, GIF, WebP, BMP, ...) en la vista Diff y en la Vista de archivo. Desactivado: el aviso binario habitual. |
| `ui.image_view_max_mib` | `32` | Las imágenes mayores que esto (MiB) no se decodifican; en su lugar se muestra una tarjeta informativa. |
| `ui.image_view_max_unit` | `"auto"` | La unidad en la que Ajustes muestra el límite: `mib`, `gib` (1024 MiB) o `auto`. Solo de visualización: el límite son siempre `image_view_max_mib` MiB, de 1 a 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | En un terminal sin protocolo de imagen: `halfblock` (caracteres de medio bloque coloreados) o `card` (solo tarjeta informativa). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom a partir del cual ampliar muestra píxeles cuadrados en lugar de suavizar: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Los paneles antes y después comparten un mismo zoom y posición de desplazamiento. |

**Aún no se usan** (se aceptan y se guardan, pero nada las lee):
`ui.graph_colorization` (eliminada de Ajustes;
se sigue aceptando al cargar), `ui.date_word_format` (eliminada de Ajustes; se sigue
aceptando al cargar). El antiguo `ui.diff_view_mode`
se lee una vez como `diff_layout` / `diff_hunks_only`.
El antiguo `ui.diff_show_whitespace` (que significaba «mostrar los cambios solo
de espacios en blanco») se lee como `diff_ignore_whitespace = true` cuando vale
`false` y el archivo no define él mismo `diff_ignore_whitespace`; nunca activa
los símbolos y nunca se reescribe. Su variable de entorno
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE` se lee del mismo modo.

## `[merge]`

Archivo: `tui.toml`.

El editor de conflictos de merge ([Resolver conflictos de merge](merge-conflicts.md)). Lo muestra Ajustes > Diff y editor.

| Clave | Por defecto | Significado |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | El ancho, en columnas, del área del editor a partir del cual A y B se muestran lado a lado (las líneas largas se desplazan lateralmente: Shift+rueda, Shift+flechas). Más estrecho, muestra un lado cada vez tras unas pestañas. `40` es el valor más bajo, `0` significa siempre lado a lado (el aviso por debajo de 40 columnas se mantiene). El editor oculta los paneles Refs y Estado mientras está abierto, así que su área suele ser toda la ventana. |

## `[keybindings]`

Archivo: `tui.toml`.

Reasigna los atajos de la TUI; Ajustes > Teclado y ratón lo edita.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # por defecto Ctrl+G
nav_prefix = "Alt+n"             # por defecto Ctrl+N
settings   = ["Ctrl+,", "F2"]    # una lista = alternativas
tab_menu   = []                  # sin asignar

[keybindings.git_prefix]         # la tecla que se pulsa tras el prefijo de git
stage_file = "z"
```

`[keybindings.<contexto>] <acción> = "<atajo>"`; un valor sustituye los valores por
defecto de esa acción, y quitar la línea los restaura. Atajos: `Ctrl+Shift+N`, `Alt+n`,
`F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Una entrada incorrecta nunca bloquea
nada: la TUI la ignora, conserva el valor por defecto y lo indica en la barra de estado.
Contextos, ids de acción, valores por defecto y reglas de conflicto: [Atajos de teclado](keybindings.md).
`[keybindings.sequence]` enlaza tus [`[[sequences]]`](config-toml.md#sequences) por id.
