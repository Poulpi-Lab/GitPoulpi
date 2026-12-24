[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · **Español** · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Referencia de `config.toml`

Todas las claves de `config.toml`, su valor por defecto y lo que hacen: los ajustes comunes a cualquier forma de usar GitPoulpi. Dónde está el archivo y cómo se elige un valor: [Referencia de configuración](config-reference.md). Los ajustes de la interfaz de terminal están en [`tui.toml`](tui-toml.md).

En las tablas, **Reinicio** significa que el valor se lee al arrancar; todo lo demás
se aplica al instante (o en la siguiente actualización, fetch o al cerrar Ajustes).

## `[general]`

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `general.default_backend` | `"git2"` | La grafía antigua del backend de git principal: `git2` o `system`. Se sigue leyendo cuando `git_backend.main` no está definido (y su variable o `--backend` siguen imponiéndose a un `git_backend.main` del archivo). Ajustes escribe `git_backend.main` y elimina esta clave. Consulta [`[git_backend]`](#git_backend-qué-implementación-hace-el-trabajo-de-git). |
| `general.auto_stash` | `"ask"` | Cuando los cambios locales bloquean un checkout (también el de una rama nueva), pull, merge, rebase, cherry-pick, revert o pop/apply de stash: `ask` (un diálogo en la TUI; la CLI y MCP fallan y nombran `--autostash`), `always` (stash, ejecutar, pop) o `never` (rechazar). Ver [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | El auto-stash también incluye los archivos sin seguimiento. |
| `general.initial_commits_in_graph` | `5000` | Commits que el Log carga primero (mínimo 500). Un valor mayor cuesta memoria y tiempo de dibujo en repositorios enormes. |
| `general.lazy_load_commits_in_graph` | `true` | Carga los commits más antiguos al desplazarte cerca del final. Desactivado: el Log se detiene en el número inicial. |
| `general.commits_per_lazy_page` | `1000` | Commits por página en segundo plano (mínimo 50). |
| `general.max_commits_in_graph` | `100000` | Dónde se detiene la carga diferida (unos 300 bytes por commit); `0` = sin límite. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch All en segundo plano cada N minutos, de 0 a 60; `0` = desactivado. **Reinicio.** |
| `general.auto_fetch_interval_unit` | `"auto"` | La unidad en la que Ajustes muestra el intervalo: `minutes`, `hours` o `auto`. Solo de visualización: el intervalo son siempre `auto_fetch_interval_minutes` minutos. `auto` (y una configuración sin la clave) elige la unidad más grande que divide los minutos de forma exacta (60 se lee «1 hora», 45 «45 minutos»); una unidad que no encaja se ignora. Ajustes escribe las dos claves; un GitPoulpi más antiguo ignora la unidad y sigue leyendo los minutos. |
| `general.fetch_on_tab_open` | `true` | Fetch All al abrir una pestaña (se omite si GitPoulpi hizo fetch de ese repositorio hace menos de 60 s). |
| `general.post_quantum_tls` | `true` | Ofrece el intercambio de claves híbrido poscuántico X25519MLKEM768 en las conexiones seguras propias de GitPoulpi: alojamiento y gestores de issues, proveedores de IA, avatares, fuentes y descargas de actualizaciones. Activado por defecto. Desactívalo si un proxy o un servidor antiguo rechaza la conexión. El tráfico del propio git (SSH incluido) no se ve afectado. Un cambio se aplica a partir de la conexión siguiente. El paso de una actualización que se ejecuta con permisos de administrador no lee este archivo y siempre ofrece el grupo híbrido. |
| `general.auto_prune` | `true` | Los fetch también podan las ramas de seguimiento remoto que ya no existen. No se puede deshacer: una ref podada vuelve en el siguiente fetch si la rama reaparece. Pon `false` para conservarlas. |
| `general.auto_prune_tags` | `false` | Un fetch elimina también los tags locales que el remoto ha eliminado (solo los que estaban en él; un tag que nunca enviaste se conserva). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Actualización de las listas de pull requests / issues y del chip de la barra de herramientas, de 0 a 120; `0` = solo a petición y por eventos. |
| `general.hosting_refresh_unit` | `"auto"` | La unidad en la que Ajustes muestra la actualización: `minutes`, `hours` o `auto`, leída como `general.auto_fetch_interval_unit`. Solo de visualización. |
| `general.hosting_post_as` | `""` | El nombre con el que se publican los mensajes en un host cuando el token del repositorio es el de un bot (un token de GitHub App), p. ej. `my-app[bot]`: se muestra en cada cuadro de texto y sirve para reconocer tus propios comentarios. Vacío: se pregunta al host y, si no, se aprende de la primera publicación. Un repositorio puede sustituirlo (Ajustes, SSH y credenciales del repositorio). |
| `general.keep_submodules_up_to_date` | `false` | Tras un checkout o pull, ejecuta `git submodule update --init --recursive` cuando un submódulo está desfasado. Ver [Submódulos](submodules.md). |
| `general.default_branch_name` | `"main"` | Primera rama de un repositorio creado con Init; vacío deja decidir a git. No renombra nada. |
| `general.delete_orig_files_after_merge` | `false` | Tras un merge que se completa, elimina los archivos de copia `*.orig`. |
| `general.optimistic_display` | `false` | «Mostrar al instante los cambios de refs»: borrar, renombrar, crear o hacer fast-forward de una rama y crear, mover o borrar un tag muestran al instante el resultado esperado (el chip de ref retirado, movido o añadido, en cursiva como pendiente) hasta que llegan las refs reales; una acción que falla se revierte y la barra de estado lo indica. Hasta entonces, una acción sobre una ref pendiente se rechaza con el motivo. Se aplica al instante. |
| `general.remember_tabs` | `true` | Reabre las pestañas de la última sesión. Desactivado, un arranque dentro de un repositorio abre solo ese repositorio, y un arranque fuera de uno abre solo Inicio. **Reinicio.** |
| `general.radar_enabled` | `true` | El [Radar](radar.md): su pestaña, sus comandos de la paleta, `Alt+R` y su consulta en segundo plano. Desactivado lo oculta todo y no se consulta nada para él. Se aplica al instante; no se muestra en una compilación sin la función `radar`. |
| `general.startup_tab_in_repo` | `"current-repo"` | La pestaña en la que se abre un arranque cuando la carpeta desde la que se inicia está dentro de un repositorio: `"current-repo"` (la pestaña de ese repositorio, abierta si hace falta), `"last"` (la pestaña activa al cerrar por última vez), `"home"` o `"radar"`. Un repositorio indicado con `--repo` abre siempre su propia pestaña. `"last"` es Inicio con `remember_tabs` desactivado o si no hay nada recordado; `"radar"` es Inicio si el Radar está desactivado o no está en la compilación. Se lee una vez al iniciar; requiere reiniciar. |
| `general.startup_tab_outside_repo` | `"home"` | La pestaña en la que se abre un arranque cuando la carpeta desde la que se inicia no es un repositorio (una carpeta de usuario, por ejemplo): `"home"`, `"last"` o `"radar"`. `"last"` es Inicio con `remember_tabs` desactivado o si no hay nada recordado; `"radar"` es Inicio si el Radar está desactivado o no está en la compilación. Se lee una vez al iniciar; requiere reiniciar. |
| `general.startup_tab_launcher` | `"last"` | La pestaña en la que se abre un arranque cuando GitPoulpi se inicia desde el acceso directo del escritorio o del menú Inicio que ha creado (pasan `--launcher`), sea cual sea la carpeta: `"home"`, `"last"` o `"radar"`. Tiene prioridad sobre los dos ajustes anteriores. `"last"` es Inicio con `remember_tabs` desactivado o si no hay nada recordado; `"radar"` es Inicio si el Radar está desactivado o no está en la compilación. Se lee una vez al iniciar; requiere reiniciar. |
| `general.group_worktree_tabs` | `true` | Mantiene las pestañas de los worktrees vinculados de un repositorio justo después de la pestaña de ese repositorio: cuando se abre un worktree, cuando una pestaña de worktree se arrastra a otro sitio (vuelve a colocarse junto a su grupo; la pestaña del repositorio encabeza el grupo y sus worktrees la siguen) y cuando se activa el ajuste. Desactivado deja las pestañas donde las pongas. |
| `general.undo_depth` | `100` | Cuántas operaciones puede retroceder Deshacer; `0` = ilimitado. |
| `general.conflict_detection` | `true` | Detección proactiva de conflictos: una insignia en el Log cuando hacer merge de la rama actual en la rama de la que partió daría conflictos, calculada en segundo plano (un merge en memoria: no cambia nada en tus archivos, el índice ni las refs). Un repositorio puede desactivarla para sí mismo (`[preferences] conflict_detection`). Las ramas base con las que compara tienen sus propias listas: [`[conflict_prevention]`](#conflict_prevention-listas-de-ramas-base). Consulta [Resolver conflictos de merge](merge-conflicts.md#prevención-de-conflictos). |
| `general.dev_mode` | ausente (automático) | Para quien compila GitPoulpi desde un checkout; nunca se muestra en Ajustes. Ausente: activado cuando el ejecutable en marcha está en `<checkout>/target/<profile>/` (`Cargo.toml` y `crates/gitpoulpi-tui` junto a `target`). `true` / `false` lo fuerza. El modo de desarrollo solo desbloquea `ui.launcher_build`. También cuenta la compilación del workspace de escritorio: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Registra lo que un shell o un agente de IA hace en ramas, tags, stashes y HEAD como entradas del historial de deshacer, marcadas como externas, para que `Ctrl+Z` pueda revertirlo. Las ediciones de archivos nunca se capturan. Requiere `undo_enabled`. Ver [Deshacer y rehacer](undo-redo.md#cambios-hechos-fuera-de-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: sin ningún registro de deshacer (lo más rápido), se borra el historial de deshacer y desaparecen los botones Deshacer/Rehacer. Ver [Deshacer y rehacer](undo-redo.md). |
| `general.active_profile` | `""` | Id del `[[profiles]]` (identidad) con el que se hacen los commits. Vacío, o un perfil con nombre o correo en blanco: `user.name` / `user.email` de git. |
| `general.external_editor` | `""` | Comando para *Abrir en <editor>* de un archivo, p. ej. `code -r {file}`. Vacío: VS Code si está instalado, si no el predeterminado del sistema. |
| `general.external_diff_tool` | `""` | Comando para *Abrir en herramienta de diff externa*: `{local}` (versión confirmada / HEAD), `{remote}` (versión del árbol de trabajo / índice). Vacío: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Comando para *Abrir en herramienta de merge externa* en una tarjeta de conflicto (un archivo binario, LFS o demasiado grande): `{base}`, `{local}` (A, actual), `{remote}` (B, entrante) y `{merged}` (el archivo donde la herramienta escribe el resultado; GitPoulpi le hace stage si la herramienta termina con éxito). Vacío: `git mergetool --no-prompt`. |
| `general.file_explorer` | según el SO | Comando para *Mostrar en la carpeta*: `{path}` (el archivo), `{dir}` (su carpeta). Por defecto: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Las tres plantillas de comando se dividen primero en argumentos (`"..."` agrupa una
palabra) y después se rellenan los marcadores, de modo que las rutas con espacios
siguen siendo un solo argumento. No interviene ningún shell.

```toml
[[profiles]]                # identidades de commit (Ajustes > Perfiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` en `config.toml`

Las pocas claves `[ui]` que son iguales sea cual sea la interfaz que uses: las herramientas externas de esta máquina, la identidad de esta instalación, qué servicios de red se consultan para los avatares y los valores por defecto de `log --format mermaid`. Se leen solo de `config.toml`; las demás claves `[ui]` están en [`tui.toml`](tui-toml.md#ui-en-tuitoml).

**Abrir una carpeta en otro sitio**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.open_in` | *(ausente)* | La lista de [Abrir en](open-in.md), un array de tablas `[[ui.open_in]]` con `label` y `command`. Ausente significa «aún sin configurar»: la lista se calcula a partir de las claves heredadas `ui.terminal_launch*` (un valor distinto de `auto` pasa a ser la primera entrada), el explorador de archivos del SO, los multiplexores y terminales detectados en el entorno (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) y los editores encontrados en el `PATH`. El primer guardado desde Ajustes escribe la lista. `open_in = []` es una lista vacía. No se puede fijar con `config set` (edita el archivo). |
| `ui.open_in_default` | `""` | Etiqueta de la entrada que ejecuta «Abrir en el predeterminado»; vacío o desconocido significa la primera entrada. |
| `ui.terminal_launch` | `"auto"` | Heredada, ver abajo y [Abrir en](open-in.md). Cómo abría un terminal el antiguo *Terminal aquí*: `auto` (el preset de `ui.launch`, si no `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), un preset, o `custom`. |
| `ui.terminal_launch_command` | `""` | La plantilla `custom`; `{repo}` es la carpeta. |

**Los comandos de `ui.open_in`** se dividen primero en argumentos (espacios en blanco, `'...'`, `"..."`) y después se sustituyen las variables dentro de cada argumento, de modo que una carpeta con espacios sigue siendo un solo argumento; no interviene ningún shell salvo que el comando inicie uno (`sh -c '... "$GITPOULPI_CWD"'`). Variables: `${cwd}` (la carpeta de la pestaña), `${repo}` (raíz del repositorio), `${name}` (nombre base de la carpeta), `${branch}` (vacío con HEAD desacoplado), `${web_url}` (la página web del remoto `origin` cuando es un proyecto de GitHub o GitLab, si no vacío; una entrada que la use se niega a ejecutarse si está vacía), `${env:NAME}` (vacío si no está definida). El antiguo `{repo}` sigue significando `${cwd}`. Cualquier otro `${...}` es un error que lo nombra. Ejemplo:

```toml
[ui]
open_in_default = "Herdr: new tab"

[[ui.open_in]]
label = "Herdr: new tab"
command = "herdr tab create --workspace ${env:HERDR_WORKSPACE_ID} --cwd ${cwd} --focus"

[[ui.open_in]]
label = "VS Code"
command = "code ${cwd}"
```

Heredadas: `ui.terminal_launch` y `ui.terminal_launch_command` se siguen leyendo (inicializan la lista mientras `ui.open_in` no exista: `custom` pasa a ser «Terminal (custom)» con `{repo}` reescrito como `${cwd}`, un id de preset pasa a ser ese preset), pero las sustituye `ui.open_in`.

**Editores de imagen**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.image_editors` | *(ausente)* | Los editores de imagen de «Editar en», un array de tablas `[[ui.image_editors]]` con `label` y `command`. Ausente significa «aún sin configurar»: la lista son los editores detectados en esta máquina (programas en el `PATH`, instalaciones Flatpak, carpetas de instalación conocidas en Windows, `/Applications` en macOS), luego la aplicación predeterminada del SO. El primer guardado desde Ajustes escribe la lista. `image_editors = []` es una lista vacía. No se puede fijar con `config set` (edita el archivo). |
| `ui.image_editor_default` | `""` | Etiqueta del editor que ejecuta «Editar en el predeterminado»; vacío o desconocido significa la primera entrada. |

**Los comandos de `ui.image_editors`** se dividen primero en argumentos (espacios en blanco, `'...'`, `"..."`) y después se sustituyen las variables dentro de cada argumento, de modo que una ruta con espacios sigue siendo un solo argumento; no interviene ningún shell. Variables: `${file}` (la ruta absoluta de la imagen), `${dir}` (su carpeta), `${name}` (su nombre de archivo), `${repo}` (la raíz del repositorio, vacío para una copia temporal), `${env:NAME}` (vacío si no está definida). Cualquier otro `${...}` es un error que lo nombra. Una imagen que no es el archivo del árbol de trabajo (la versión de un commit, el índice, un archivo eliminado) se abre como una **copia temporal de solo lectura**, de modo que un editor no puede tocar el repositorio. Los editores sin línea de comandos (Affinity Photo de la Microsoft Store, algunas instalaciones de Photoshop) no están en los presets: escribe una entrada personalizada. Ejemplo:

```toml
[ui]
image_editor_default = "GIMP"

[[ui.image_editors]]
label = "GIMP"
command = "gimp ${file}"

[[ui.image_editors]]
label = "Paint.NET"
command = "\"C:\\Program Files\\paint.net\\paintdotnet.exe\" ${file}"
```

**Lanzador e identidad**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.logo_color` | `""` | Combinación de colores del logo en la ventana Acerca de, un slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); vacío o desconocido significa el valor por defecto de la compilación (`lavender`). Se escribe al hacer clic en el logo o elegir un color en Acerca de. |
| `ui.command_alias` | `""` | El nombre del comando que inicia GitPoulpi desde un terminal, por ejemplo `gp` (Ajustes > Lanzador, `gitpoulpi alias create`). Vacío: ninguno. Solo letras, dígitos, `-`, `_` y `.`. Es únicamente el nombre que usa el botón **Crear: alias del comando**; no existe nada hasta que lo creas. |
| `ui.command_alias_add` | `""` | El nombre del segundo comando, por ejemplo `gpa`, que ejecuta `gitpoulpi --add`: abre la carpeta actual en una pestaña nueva del GitPoulpi que ya está en marcha (Ajustes > Lanzador, `gitpoulpi alias create gpa --add`). Vacío: ninguno. Mismas reglas de nombre; el botón **Crear** lo crea junto con `ui.command_alias`. |
| `ui.launcher_build` | `"current"` | Solo en modo de desarrollo (véase `general.dev_mode`; solo entonces se muestra en Ajustes > Lanzador, y si no se ignora). `"current"`: los accesos directos y el alias del comando inician la compilación que los creó. `"newest"`: inician la compilación más reciente entre `target/dist` y `target/release` del checkout, decidida en cada clic, e iniciar cualquiera de las dos nunca los reescribe. Para el programa de escritorio, `"newest"` elige entre `desktop/target/dist` y `desktop/target/release`, nunca una compilación del terminal. |

**Búsqueda de avatares**

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Orden de búsqueda: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. A un host de GitLab solo se le pregunta mediante un perfil conectado. |

**Valores por defecto de Mermaid** (`log --format mermaid`; el Copiar como gitGraph de Mermaid del Log recuerda sus elecciones desde el popup)

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Detalle del Copiar como gitGraph de Mermaid del Log: `structure`, `refs`, `subjects`, `full` (se recuerda desde el popup; el valor por defecto de `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Dirección de ese grafo: `lr` (de izquierda a derecha) o `tb` (de arriba abajo). |
| `ui.mermaid_fence` | `false` | Envuelve el script de Mermaid copiado en un bloque de código `mermaid`. |
| `ui.mermaid_subject_width` | `40` | Los asuntos de los commits se recortan a este número de caracteres en los ids de Mermaid (`subjects`, `full`). |

## `[editor]`

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `editor.tab_size` | `4` | Columnas por tabulación, de 1 a 8 (editor y diffs). |
| `editor.eol` | `"auto"` | Fin de línea que escribe el editor integrado: `auto` (conserva el del archivo), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Colores del lenguaje en el editor. |
| `editor.line_numbers` | `true` | Números de línea en el editor y en los diffs. |
| `editor.follow_selection` | `true` | Mientras el editor está abierto, seleccionar otro archivo en el panel derecho lo abre también en el editor, tras preguntar si se guardan los cambios pendientes. Un archivo que no se puede editar se abre en su vista habitual; un archivo de un commit sale del editor hacia su diff. |

## `[git]`, `[credentials]`, `[ssh]`

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `git.pull_mode` | `"merge"` | Lo que hace Pull (botón, `Ctrl+G p`, `Git: Pull`): `merge` (fast-forward cuando es posible), `ff_only`, `rebase`. Siempre se pasa a git de forma explícita. El antiguo `fetch_all` se lee como `merge`. |
| `git.push_behavior` | `"direct"` | `direct` hace push al remoto por defecto; `ask` muestra antes el menú de remotos. |
| `git.push_group_preflight` | `true` | Antes de hacer push de una rama a varios remotos, comprueba antes cada destino (`ls-remote`, más un fetch de ese remoto solo si difiere), de modo que un problema en un remoto posterior se encuentre antes del primer push. |
| `git.commit_graph_maintenance` | `true` | Mantiene al día el archivo commit-graph de git (`objects/info/commit-graph`, el único archivo que también lee libgit2) de cada repositorio abierto: el daemon lo escribe con `git commit-graph write --reachable --changed-paths` cuando falta o cuando la punta de una rama no está en él (commits nuevos, un fetch), unos segundos después de una petición para el repositorio, con prioridad baja, una escritura cada vez, nunca por encima del bloqueo de otro programa. Respeta `core.commitGraph = false`. `false`: GitPoulpi nunca lo escribe. Activado por defecto porque el propio git mantiene el archivo por defecto (`gc.writeCommitGraph`) y es una caché, no un ajuste: nada cambia en tu configuración. Se aplica al instante. |
| `git.merge_fast_forward` | `"never"` | Qué hace un merge que inicias (menú de la rama, arrastrar y soltar, paleta, `gitpoulpi merge`) cuando la rama podría avanzar con fast-forward: `never` crea siempre un commit de merge (`--no-ff`), `allowed` hace fast-forward cuando es posible (el comportamiento por defecto de git, se aplica `merge.ff`), `only` hace fast-forward o rechaza. La elección propia de un repositorio (Ajustes > Opciones de merge, `merge_fast_forward` en su `repo-state.toml`) prevalece; los `--ff`, `--no-ff` y `--ff-only` de la CLI prevalecen sobre ambas. En vivo. |
| `git.default_encoding` | `"utf-8"` | Codificación para el texto que **no** es UTF-8 válido (contenido de archivos, blame, diffs, mensajes de commit sin cabecera `encoding`): cualquier etiqueta WHATWG (`windows-1252`, `shift_jis`, ...). Solo afecta a la visualización; el staging nunca recodifica. Un repositorio puede anularla. |
| `git.lfs_enabled` | `true` | Muestra y maneja Git LFS. Un repositorio puede anularla. Ver [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Antes de un pull o push de un repositorio que usa LFS, instala sus filtros LFS / hook pre-push (`git lfs install --local`, solo este repositorio) si faltan. Ver [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *No se usan*: `core.autocrlf` / `core.eol` de un repositorio son ajustes propios de git, que se editan en Ajustes > Git y codificación (o con `gitpoulpi repo-config`). Lo mismo vale para `core.fsmonitor` y `core.untrackedCache` (los interruptores de la página escriben `true` o quitan la clave). |
| `credentials.https_mode` | `"credential_helper"` | Autenticación HTTPS para fetch, pull, push, clone: `credential_helper` (el de git), `prompt` (ignora los gestores; git pregunta en un terminal, así que falla en el daemon en segundo plano), `none` (solo remotos públicos). Los antiguos valores `encrypted_file` se leen como `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Tipo que crea *Generar par de claves*: `ed25519`, `rsa` (4096 bits) o `ecdsa` (NIST P-256); el archivo es `gitpoulpi_<tipo>`. SSH en sí siempre usa tu ssh-agent y tu configuración de ssh. |
| `ssh.private_key_path`, `ssh.public_key_path` | sin definir | Los registra *Generar par de claves*. Cuando `ssh.private_key_path` está definida, fetch, pull, push y clone ejecutan git con `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` hace lo mismo (ssh elige la clave del agente que coincide) cuando la ruta privada está vacía. Un `GIT_SSH_COMMAND`/`GIT_SSH` en el entorno o un `core.sshCommand` en la configuración de git (el anclaje por repositorio, `gitpoulpi ssh-command set --key`) tiene prioridad. Se leen antes de cada transferencia, así que los cambios se aplican a la siguiente. |

## `[git_backend]` (qué implementación hace el trabajo de git)

Ajustes > **Backend de git**. En vivo: el daemon los lee en cada petición, así que un
cambio se aplica a la siguiente operación sin reiniciar (un `--backend` con el que se
inició el daemon sigue imponiéndose para el backend principal).

```toml
[git_backend]
main = "system-git"           # absent: general.default_backend, else libgit2

[git_backend.operations]
status = "libgit2"            # absent or "inherit": the main backend
```

| Clave | Valor por defecto | Valores y efecto |
|---|---|---|
| `git_backend.main` | sin definir (libgit2) | `libgit2` (dentro del proceso, sin proceso para la mayoría de las lecturas; lo que no sabe hacer exactamente como git se lo sigue pasando al programa `git`), `system-git` (el `git` instalado) o `wsl` (git dentro de una distribución de WSL, solo Windows, véase [Git en WSL](#git-en-wsl)). Se aceptan las palabras antiguas `git2` y `system`. |
| `git_backend.wsl_distro` | `""` | La distribución de WSL en la que `wsl` ejecuta git, tal como la nombra `wsl --list`; vacío: la distribución predeterminada de WSL. Prevalece el valor propio de un repositorio. |
| `git_backend.operations.repository` | `"inherit"` | Abrir y crear repositorios (aún no hay repositorio, así que la elección propia de un repositorio no se aplica). |
| `git_backend.operations.status` | `"inherit"` | El estado y el estado del rebase. libgit2 sigue usando `git` en un repositorio LFS y mientras hay un rebase en curso. |
| `git_backend.operations.log` | `"inherit"` | El Log, los mensajes y estadísticas de los commits, el reflog, los nombres del mailmap. libgit2 sigue usando `git` para un log filtrado por ruta. El recuento total de commits es `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Los diffs. libgit2 sigue usando `git` para los diffs del árbol de trabajo y del índice en un repositorio LFS. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Contenido de archivos, listados de árboles, búsqueda en el árbol, listas de punteros LFS. |
| `git_backend.operations.refs` | `"inherit"` | Listas de ramas, tags, remotos, stashes, worktrees y submódulos; resolución de revisiones, bases de merge, adelante/detrás. |
| `git_backend.operations.conflicts` | `"inherit"` | Listas y etapas de conflictos, predicción de conflictos. Una vez hay conflictos, listarlos y el merge de 3 vías de un archivo usan `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, descartar. Los hunks y las líneas, y todo en un repositorio LFS, usan `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Con hooks de commit, o al terminar un merge, un cherry-pick o un revert, libgit2 pasa el commit a `git`. |
| `git_backend.operations.branches` | `"inherit"` | Crear, renombrar, borrar, fijar el upstream, fast-forward. El fast-forward de la rama actual, y todo en un repositorio LFS, usan `git`. |
| `git_backend.operations.tags` | `"inherit"` | Crear, borrar, anotar y mover tags. |
| `git_backend.operations.reset` | `"inherit"` | Reset: solo `soft` lo hace libgit2; `mixed` y `hard` siempre usan `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword y amend. |
| `git_backend.operations.config` | `"inherit"` | La configuración de git del repositorio, su comando SSH, las URL de los remotos (un remoto aún sin URL usa `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Las instantáneas del historial de deshacer; el propio historial de deshacer prueba primero libgit2, se elija lo que se elija. |

Cada clave `git_backend.operations.*` de arriba admite `inherit`, `libgit2`, `system-git` o `wsl` (solo Windows).

Las familias que solo hace un programa git admiten `inherit`, `system-git` o `wsl` (solo Windows); `libgit2` se acepta, pero nunca responde por ellas. `inherit` usa el backend principal cuando es un programa git (`system-git` o `wsl`); si no, `system-git`.

| Clave | Valor por defecto | Qué cubre |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, comprobaciones de remotos y refs remotas. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, el checkout de una rama de seguimiento, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick y revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktrees. |
| `git_backend.operations.submodules` | `"inherit"` | Submódulos. |
| `git_backend.operations.rewrite` | `"inherit"` | Reescritura del historial, división de commits, ediciones del mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Archivos de parche, `git am`, descarte de hunks. |
| `git_backend.operations.file_history` | `"inherit"` | El historial de un archivo. |
| `git_backend.operations.patch_ids` | `"inherit"` | Equivalencia por patch-id (`git cherry`). El patch-id de libgit2 no es el que compara git. |
| `git_backend.operations.remotes` | `"inherit"` | Añadir, renombrar y eliminar remotos. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Resolución de conflictos. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Ediciones de ignore, atributos y finales de línea; borrado de archivos. |
| `git_backend.operations.recovery` | `"inherit"` | Operaciones interrumpidas, el bloqueo del índice, commits perdidos. |

`gitpoulpi config set` rechaza `wsl` fuera de Windows; un archivo que lo nombre (sincronizado desde un equipo Windows) se carga igualmente, y allí el git del sistema hace ese trabajo. La opción `--backend` solo conoce `git2` y `system`.

Un repositorio los anula en su `repo-state.toml` (`[preferences.git_backend]`,
la misma forma). De más fuerte a más débil: la elección del repositorio para la operación, el `main` del
repositorio, la elección global para la operación, el `main` global.

### Git en WSL

`wsl` ejecuta git dentro de una distribución Linux del Subsistema de Windows para Linux. Necesita WSL, una distribución y git 2.34 o más reciente en ella; si no, cada operación enviada allí falla con un mensaje que dice qué falta, y Ajustes no ofrece la opción. GitPoulpi inicia un único `wsl.exe` por distribución para todos sus comandos de git (iniciar `wsl.exe` cuesta mucho más que la mayoría de los comandos de git), que ejecuta un pequeño asistente copiado en `~/.cache/gitpoulpi/` de la distribución la primera vez que se usa. Funcionan tanto las distribuciones WSL 1 como WSL 2: GitPoulpi solo habla con `wsl.exe`. Para un repositorio en una unidad de Windows, WSL 1 suele ser el más rápido con git (lee la unidad directamente, mientras que WSL 2 pasa por una capa de uso compartido de archivos); para un repositorio en el sistema de archivos propio de la distribución, lo es WSL 2.

| Tema | Qué ocurre |
|---|---|
| Rutas | Las rutas de Windows pasan a rutas de WSL y viceversa: `C:\x` es `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (o `\\wsl$\...`) es `/x` en esa distribución. Un repositorio dentro de otra distribución, o en un recurso compartido de red, no es accesible. |
| Finales de línea | Git para Windows suele fijar `core.autocrlf` en su propia configuración, que Git en WSL no lee. Para un árbol de trabajo en una unidad de Windows, GitPoulpi entrega a Git en WSL los `core.autocrlf` y `core.eol` de Windows como su configuración de sistema, de modo que ambos vean los mismos archivos; tu `~/.gitconfig` de WSL y la configuración del propio repositorio siguen prevaleciendo. |
| Modos de archivo | En una unidad de Windows los archivos aparecen como ejecutables para Linux; los repositorios creados por Git para Windows tienen `core.filemode = false`, que Git en WSL respeta. Un repositorio creado por Git en WSL en una unidad de Windows obtiene la misma respuesta del propio git. |
| Un solo lado por repositorio | Git para Windows y Git en WSL registran detalles de archivo distintos en el índice, así que cuando uno lo actualiza, el otro vuelve a leer todos los archivos. Mantén cada repositorio en un solo lado: Ajustes y el log avisan cuando las operaciones de índice de un repositorio se reparten entre los dos. |
| Remotos y configuración | Los valores escritos en la configuración del repositorio conservan su grafía, para que las herramientas de Windows puedan seguir usándolos: un remoto añadido como `C:\x\repo.git` se queda así, y Git en WSL llega a él mediante una reescritura de URL que GitPoulpi le entrega para cada comando de red (también la forma `file:///C:/...` de Git LFS). Los demás valores de configuración con rutas de Windows (un asistente de credenciales o un comando de hook, una clave de firma, un `lfs.url`) no se traducen. |
| Actualización del índice | Antes de los comandos que se fían de los detalles de archivo del índice sin comprobarlos (`reset`, `read-tree`, `sparse-checkout`), GitPoulpi actualiza el índice para Git en WSL, de modo que los detalles que registró Git para Windows no le hagan rechazar un archivo como modificado. |
| Worktrees | Un worktree creado por Git en WSL registra rutas de Linux en su archivo `.git`, que las herramientas de Windows no pueden seguir (y al revés). |
| Reftable | Un repositorio con el formato reftable necesita git 2.45 o más reciente en la distribución. |
| Credenciales | Git en WSL usa el asistente de credenciales de su propia configuración. Para compartir el Credential Manager de Git para Windows, ejecuta en WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. El inicio de sesión propio de un repositorio fijado en GitPoulpi sigue aplicándose, con las rutas de programa traducidas. |
| SSH | El `ssh`, las claves y el agente propios de la distribución. Un archivo de clave en una unidad de Windows suele ser rechazado por ssh allí (sus permisos parecen demasiado abiertos). |
| Hooks, LFS, firma | Los hooks se ejecutan en Linux (con herramientas de Linux); Git LFS necesita `git-lfs` instalado en la distribución; la firma usa el `gpg` o el ssh de la distribución. |

## `[[integrations]]` (alojamiento y gestores de issues)

Lo escribe Ajustes > Integraciones o `gitpoulpi hosting integrations add`. Todos los
tipos tienen cliente (solo tokens personales, sin OAuth).

```toml
[[integrations]]
id = "corp"                         # lo que toma --id; el token se guarda bajo integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # de aquí se deriva la raíz de la API
token_ref = "integration:corp"      # una referencia, nunca el token
name = "Corp GitLab"                # nombre para mostrar, opcional
account = "me@example.com"          # opcional, consulta más abajo
enabled = true                      # false: se ignora al buscar el host
```

Un servidor autoalojado puede usar http sin cifrar: `url = "http://localhost:3000"` se conserva
tal cual (el esquema y el puerto llegan a cada petición, y un remoto en ese host
coincide con el perfil). Un token enviado por http sin cifrar viaja en claro, así que usa
http solo en una red local o de confianza.

`kind` también acepta `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` y `gerrit`
(Gitea y Forgejo comparten un cliente; un perfil de Forgejo usa por defecto `https://codeberg.org`). Jira,
Trello, Linear, YouTrack y Redmine son solo gestores de issues; Gerrit es solo de revisión (sus cambios son las
pull requests, no tiene issues). Bitbucket Cloud no tiene gestor de issues.

`account` es la identidad no secreta que acompaña al token, vacía y omitida en la
mayoría de los tipos: el correo de la cuenta Atlassian para `jira_cloud` y `bitbucket`
(una cuenta de Bitbucket vacía significa un token de acceso de workspace o de
repositorio, enviado como Bearer), la clave de API para `trello`, el nombre de usuario para `gerrit`
(el token es su contraseña HTTP, enviada como HTTP basic). El token en sí
sigue siendo el único secreto. Para `azure_devops` la `url` es
`https://dev.azure.com/<organization>`; una URL
`https://<organization>.visualstudio.com` se lee como la misma organización.
Para `azure_devops_server` es la raíz de la colección, como
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (la cuenta conectada) y `ssh` (la clave elegida para el perfil) se escriben
por ti. El token sale de `GITPOULPI_TOKEN_<ID>` (id en mayúsculas, caracteres no
alfanuméricos como `_`), si no del token guardado, si no de tu gestor de credenciales
para ese host cuando solo lo usa un perfil (solo perfiles de GitHub y GitLab: los
demás tipos nunca leen el gestor de credenciales). Detalles: [Alojamiento y
gestores de issues](hosting-integration.md). La antigua tabla
`[[hosting]]` *no se usa*.

Para `local_markdown` (una carpeta de notas Markdown como origen de issues) `url` es la
carpeta, relativa a cada repositorio o absoluta, y no hay token. Su tabla opcional
`[integrations.local]` fija `statuses` (el orden de las columnas del tablero, por
defecto `todo`, `doing`, `done`), `done_status` (por defecto `done`),
`reference_prefix` (`LOC` muestra `LOC-12`) y `me` (qué significa "asignado a mí").
Ver [Issues locales y Obsidian](local-issues.md).

### `git_https` (usar esta cuenta para git por HTTPS)

Clave opcional de un perfil de host de código, `false` (y omitida) por defecto:

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull y push de los remotos https:// de gitlab.example.com inician sesión con este token
```

Activada, todo repositorio con un remoto `https://` en el host del perfil usa el
token del perfil para git en lugar del credential helper del sistema (sin ventana de Git
Credential Manager). Precedencia, de mayor a menor: el propio ajuste HTTPS de `repo-auth`
del repositorio, luego este valor por defecto, luego los helpers del sistema.
`gitpoulpi repo-auth show` nombra la fuente efectiva (`https_source`:
`repository`, `integration_default` o `system`, y `https_source_text`, por
ejemplo `integration default: gitlab`). Rigen los mismos rechazos que con un
`repo-auth set --https integration:<id>` explícito: el token se envía solo al
host del propio perfil, solo por `https`, y un perfil desactivado, sin confianza
o sin token rechaza la transferencia en lugar de recurrir a las credenciales de
la máquina. Un repositorio cuyos remotos son ssh, de otro host o de `http` plano
no se ve afectado. Solo un perfil por host puede tenerlo activado: activarlo en un
segundo se rechaza (un archivo editado a mano con dos se lee como el primero en el
orden del archivo, y `repo-auth show` avisa). Se ajusta con
`gitpoulpi hosting integrations git-https <id> --enabled on|off` o en
Ajustes > Integraciones (la casilla de un perfil conectado). Un repositorio que
también tiene remotos en otro host debería mantener un ajuste `repo-auth` explícito:
con el valor por defecto, ese otro host no recibe ninguna credencial de este perfil ni
ningún aviso.

### `[integrations.radar]` (listas de toda la cuenta)

Tabla opcional de un perfil de host de código (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; no Bitbucket Cloud). Si falta,
todas las claves están desactivadas. La escribe `gitpoulpi hosting integrations radar`; la leen
`gitpoulpi hosting radar` y el Radar, y se edita en Ajustes > Integraciones (el bloque Radar de un perfil conectado).

```toml
[integrations.radar]
review_requests = true    # solicitudes que esperan mi revisión, todos los repositorios
open_requests = false     # todas las solicitudes abiertas de mis espacios de nombres
include_drafts = false    # mantiene las solicitudes en borrador en estas listas
assigned_issues = true    # issues abiertos asignados a mí, todos los repositorios
namespaces = ["acme", "orbit/products"]  # una entrada por línea en Ajustes; vacío = sin límite
namespaces_regex = false  # true: cada entrada es una expresión regular sobre la ruta completa del repositorio
review_mode = "ask"       # ask | clone | api
```

| Clave | Por defecto | Significado |
|---|---|---|
| `review_requests` | `false` | Solicitudes abiertas que piden tu revisión, esté o no clonado el repositorio |
| `open_requests` | `false` | Todas las solicitudes abiertas de tu propio espacio de nombres y de cada organización o grupo al que perteneces (o de `namespaces`), nunca «todo lo que ve el token» |
| `include_drafts` | `false` | Las solicitudes en borrador quedan fuera de estas listas salvo que esto esté activado |
| `assigned_issues` | `false` | Issues abiertos asignados a ti, todos los repositorios |
| `namespaces` | `[]` | Qué repositorios conserva cada lista (solicitudes de revisión, issues asignados, solicitudes abiertas); vacío significa sin límite, y entonces `open_requests` busca en tu propio espacio de nombres más todas tus pertenencias (GitHub: se buscan 12 como máximo, GitLab: 10 grupos y 10 proyectos propios, Gitea, Forgejo y Gerrit: 10). Una entrada coincide con la ruta completa de un repositorio (`group/sub/project`, en Azure DevOps `Project/repo`, en Bitbucket Data Center `KEY/repo`) cuando es igual a ella o es un prefijo de ruta que termina en `/`: `orbit` conserva `orbit/products/x`, no `orbitx/y`; se ignoran las mayúsculas. Ajustes muestra una entrada por línea; un archivo antiguo puede contener una sola cadena separada por comas (`"orbit, formation"`), que se sigue cargando y se guarda de nuevo como lista |
| `namespaces_regex` | `false` | Lee cada entrada de `namespaces` como una expresión regular comparada con la ruta completa del repositorio, tal como la escribes (así `^orbit/(products\|infra)/` ancla al inicio; sin `^` ni `$` coincide en cualquier parte de la ruta; añade `(?i)` para ignorar las mayúsculas). Entonces `open_requests` busca en tus pertenencias y las expresiones filtran las filas. Una expresión no válida se muestra bajo el campo en Ajustes y no se guarda; en un archivo editado a mano deja las listas vacías con una nota |
| `review_mode` | `"ask"` | Qué hace revisar una solicitud cuyo repositorio no está clonado: `ask`, `clone` (clonarlo y luego revisar) o `api` (revisar mediante la API del host) |

Las respuestas se guardan en caché por perfil en `radar-account.json`, junto a
`config.toml`, durante cinco minutos; el archivo es una caché y se puede borrar sin problema.

### El almacén de confianza (no está en `config.toml`)

En qué se confió para cada integración y perfil de IA con clave de API (su dirección,
el id de cuenta, una clave de certificado fijada, si se permitió http sin cifrar) vive en
`trust.toml`, en la carpeta de datos privada que solo lee el usuario (`<data>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` en Windows, `~/.local/share/gitpoulpi/private/`
en Linux). A propósito no forma parte de `config.toml`: quien pueda editar la
configuración no debe poder ampliar la confianza editándola. Cámbialo con
`gitpoulpi hosting integrations trust` y `gitpoulpi ai trust` (consulta
[la comprobación de seguridad](hosting-integration.md#la-comprobación-de-seguridad)); GitPoulpi
reescribe el archivo, no se edita a mano.

## `[mcp]` (lo que pueden hacer los agentes de IA)

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `mcp.allow_mutations` | `false` | Desactivado: se rechazan las herramientas MCP que cambian algo; las lecturas, `ui_*` y las propuestas siguen funcionando. `true` permite a los agentes modificar el repositorio. |
| `mcp.mutation_allowlist` | `[]` | No vacía: solo estos nombres de herramienta pueden cambiar cosas (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: rechaza las herramientas `ui_*` que mueven tu ventana (no `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (la ventana muestra un chip que confirmas), `auto` (se aplica salvo que estés ocupado), `off`. `--ui-control` en el comando del servidor lo anula por agente. También se aplica a `gitpoulpi ui show`. |
| `mcp.allow_history_purge` | `false` | Solo en `config.toml` (sin fila en Ajustes). `true` muestra a los agentes la herramienta `rewrite_purge` (sigue necesitando `allow_mutations`). Desactivado, el agente no ve la herramienta: una purga elimina para siempre el historial antiguo de una reescritura, su deshacer y sus reflogs. La CLI y la TUI no dependen de este ajuste. |
| `mcp.allow_ui_propose` | `false` | Permite `ui_propose_*` / `gitpoulpi ui propose`: diálogos rellenados de antemano que confirmas tú mismo. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (y su alias `gitpoulpi-mcp`) se niegan a arrancar, con un mensaje que nombra esta clave. Ajustes > Agentes y MCP > *Servidor MCP*. Se lee cuando un agente arranca el servidor. |
| `mcp.bind` | `"127.0.0.1:8808"` | La dirección en la que escucha `--http` cuando no das ninguna (`--http ADDR` / `--bind` tienen prioridad). Solo loopback salvo con `--allow-remote`. Vacío o el antiguo `"stdio"` significan el valor por defecto. Ajustes > Agentes y MCP > *Puerto del servidor MCP* edita el puerto y conserva el host. |
| `mcp.http_auth` | `true` | `--http` solo responde a una solicitud con `Authorization: Bearer <token>` (el token de `gitpoulpi mcp token`). `false` quita la comprobación; el servidor avisa entonces por stderr y `--allow-remote` se rechaza. Ajustes > Agentes y MCP > *Autenticación HTTP*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (un certificado generado una vez en la carpeta de datos privada, con su huella SHA-256 impresa al arrancar) o `files` (`tls_cert` y `tls_key`). Con TLS activado, el servidor termina TLS él mismo y no existe ningún listener sin cifrar. Ajustes > Agentes y MCP > *TLS*. |
| `mcp.tls_cert` | `""` | Cadena de certificados PEM que se usa con `tls = "files"`. |
| `mcp.tls_key` | `""` | Clave privada PEM que se usa con `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Declaras que un túnel o proxy inverso delante del endpoint se encarga del cifrado. No se puede comprobar desde dentro del servidor, así que `--allow-remote` sin TLS necesita que esté activado. El tramo entre el proxy y el servidor va en texto plano por esa red. Ajustes > Agentes y MCP > *Detrás de un túnel o proxy inverso*. |
| `mcp.allow_sensitive_staging` | `false` | Solo en `config.toml`. Desactivado, las herramientas de stage de MCP no ofrecen `allow_sensitive`, y un stage que añadiría un archivo marcado (consulta `[privacy]`) se rechaza con un mensaje que le dice al agente que te pregunte. Activado, un agente puede pasar `allow_sensitive`. La CLI y la TUI no dependen de esto: te preguntan. |

`allow_mutations`, `mutation_allowlist` y `allow_ui` controlan solo el servidor MCP;
la CLI es tu propio shell y no la limitan. Consulta [MCP y
agentes](mcp-and-agents.md#permisos).

## `[ai]` (IA integrada, desactivada por defecto)

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `ai.enabled` | `false` | El interruptor. Desactivado, no se muestra nada de IA en ningún sitio y no se envía nada. |
| `ai.default_profile` | `"default"` | Id del perfil que usan las acciones cuando no nombran ninguno. |
| `ai.global_instructions` | `""` | Texto añadido al prompt de cada acción. Puede usar `${repo}`, `${uilang}`, ... (ver [IA > Variables de los prompts](ai.md#variables-del-prompt)); igual para las instrucciones por acción y las del repositorio. |
| `ai.actions.<action>.profile` | `""` | Perfil de una acción; vacío = el predeterminado. Acciones: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Un espacio de trabajo (`workspaces.toml`, `[workspace.ai_instructions]` y `[workspace.ai_overrides.<action>]`) y un repositorio pueden añadir a estas instrucciones o reemplazarlas: ver [IA](ai.md#instrucciones). |
| `ai.actions.<action>.instructions` | `""` | Texto añadido solo para esa acción. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` o `no`: si el agente local de un borrador de revisión de código trabaja dentro del repositorio en esa ejecución, sustituyendo el `workdir` del perfil de IA. Un repositorio puede fijar el suyo (`gitpoulpi ai review-context --repo`). Ver [IA > Contexto de la revisión](ai.md#contexto-de-la-revisión). |
| `ai.review.include_claude_md` | `true` | Da a un borrador de revisión de código el `CLAUDE.md` del repositorio (raíz, leído en la rama a la que apunta la solicitud; cortado a 200 KB). |
| `ai.review.include_agents_md` | `true` | Lo mismo para `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Un archivo más para un borrador de revisión de código: una ruta relativa a la raíz del repositorio, una ruta absoluta o un enlace a un archivo de un host de código (se lee con el perfil de integración que coincida, si no de forma anónima). Todos los archivos juntos se cortan a 200 KB. |
| `ai.privacy.redact_secrets` | `true` | Sustituye cada secreto que reconoce el escáner en una petición (un token, un bloque de clave privada, una contraseña en una URL, un valor `password = ...` que parece aleatorio) por `[REDACTED:<rule>]` antes de que salga. Ajustes > IA muestra un aviso rojo mientras está desactivado. |
| `ai.privacy.exclude_sensitive_files` | `true` | Deja fuera de lo que se envía el diff de todo archivo que coincida con `privacy.sensitive_patterns`. Un agente local que trabaja en la carpeta del repositorio aún puede leer archivos por sí mismo: consulta [IA > Privacidad](ai.md#privacidad). |
| `ai.limits.conflict_bytes` | `40000` | Máximo de bytes que puede tener un conflicto de merge (sus bloques base, actual y entrante juntos) cuando «Sugerir una resolución» lo envía. Por encima, GitPoulpi no falla: avisa y ofrece *Enviar igualmente* (solo esta petición), *Abrir ajuste* y *Cancelar*; un conflicto nunca se corta. El límite es una protección propia de GitPoulpi, no del modelo: súbelo si tu modelo tiene margen. Se mantiene entre 1000 y 50000000; se cambia en Ajustes > IA > Límites. Los demás topes de abajo funcionan igual y están todos en ese grupo. |
| `ai.limits.diff_bytes` | `200000` | Máximo de bytes del diff que puede llevar un mensaje de commit, una explicación, un nombre de stash, una descripción de pull request, un plan de commits o una división de commit, y del diff completo de una revisión de código. Por encima, nada se corta en silencio: en la TUI *Por encima del límite de la IA* ofrece *Enviar todo* (solo esta petición, sin cortar), *Enviar recortado* (se omite el final, como antes), *Abrir ajuste* y *Cancelar*; la CLI y MCP truncan e informan en `truncated` (`--send-all` lo envía todo). Se mantiene entre 1000 y 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Máximo de bytes del diff de un archivo en una revisión de código. Por encima, la misma pregunta y las mismas dos respuestas; *Enviar recortado* acorta ese archivo con una nota visible. Mismo rango. |
| `ai.limits.review_text_bytes` | `200000` | Máximo de bytes de la descripción de la pull request revisada. Por encima, *Enviar recortado* corta la descripción con una nota `[text cut]`. Mismo rango. |
| `ai.limits.review_threads_bytes` | `200000` | Máximo de bytes de la lista de comentarios de revisión que ya existen (se dan para que el modelo no los repita). Por encima, *Enviar recortado* corta la lista. Mismo rango. |
| `ai.limits.review_context_file_bytes` | `200000` | Máximo de bytes de un archivo de contexto del proyecto (`CLAUDE.md`, `AGENTS.md`, el archivo extra) dado a una revisión de código. Por encima, *Enviar recortado* acorta el archivo con una nota. Mismo rango. |
| `ai.limits.review_context_bytes` | `200000` | Máximo de bytes de todos los archivos de contexto juntos. Por encima, *Enviar recortado* acorta el archivo que lo cruza y omite los siguientes. Mismo rango. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Máximo de bytes de todo lo que recibe una respuesta redactada (o una descripción de issue) además de tu propio texto: el elemento y su conversación. Por encima, los comentarios más antiguos se dejan fuera primero y el recorte se indica en `truncated`. Mismo rango que los demás límites de bytes. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Máximo de bytes de un archivo del repositorio que recibe una respuesta redactada. Se usa cuando la IA lee el repositorio. Mismo rango. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Máximo de bytes del mapa del repositorio que recibe una respuesta redactada. Se usa cuando la IA lee el repositorio. Mismo rango. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Máximo de resultados de búsqueda que se conservan por término de búsqueda de una respuesta redactada. Se usa cuando la IA lee el repositorio. Se mantiene entre 1 y 200. |
| `ai.limits.hosting_reply_terms` | `8` | Máximo de términos de búsqueda que consulta una respuesta redactada. Se usa cuando la IA lee el repositorio. Se mantiene entre 1 y 50. |
| `ai.limits.<limit>_enabled` | `true` | Si se aplica el límite del mismo nombre, una clave por cada límite de arriba (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): la casilla justo delante de su número en Ajustes > IA > Límites. `false` significa sin límite para esa entrada: se envía completa, sin preguntas, y nada se informa como cortado (CLI y MCP incluidos). El número se queda en el archivo, así que `true` recupera el mismo límite. Si falta, vale `true`. |
| `ai.hosting_reply.base_prompt` | `""` | El prompt base de las dos acciones de escritura (`hosting_reply`, `issue_body`). Vacío usa el integrado; el texto que pongas aquí lo sustituye, y los niveles de instrucciones lo siguen aplicándose. Se edita en Ajustes > IA > Respuestas en un host. |
| `ai.hosting_reply.read_repository` | `false` | Si «Dejar que la IA lea el repositorio» aparece marcada al empezar. Desactivado por defecto: el repositorio solo se lee cuando lo marcas para ese uso. Un agente local o un perfil de API lo lee entonces como se describe en [el capítulo de IA](ai.md#acceso-al-repositorio). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Conserva la sesión de un agente local entre dos respuestas cuando su harness lo admite. Surte efecto cuando la IA puede leer el repositorio. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Cuánto tiempo se reutiliza un contexto del repositorio construido para una respuesta. Se mantiene entre 1 y 1440. Surte efecto cuando la IA puede leer el repositorio. |
| `ai.sent_preview.<action>` | `true` | Una clave por acción (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): muestra «Revisa lo que se envía» antes de que salga la petición. «No mostrar más para ...» del diálogo escribe `false`; Ajustes > IA > *Mostrar lo que se envía antes de...* las vuelve a activar. `rewrite_script` y `rewrite_rules` se aceptan pero no tienen efecto: los diálogos de reescritura del historial siempre muestran su propio panel. `worktree_name` también se acepta sin efecto: solo envía lo que escribiste en el diálogo Crear worktree y los nombres de las ramas locales. |

La tabla propia de un repositorio `[preferences.ai_review]` (en su `repo-state.toml`, o la entrada de un repositorio que no
está clonado en `remote-reviews.toml`) admite las mismas claves, todas opcionales, más `no_extra_file = true`: ningún
archivo adicional para ese repositorio, diga lo que diga `ai.review.extra_file`. Una clave sin fijar, un `extra_file` sin
fijar y un `no_extra_file` ausente heredan el valor global; fijar `extra_file` a un archivo borra el interruptor y viceversa.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # vacío = el valor por defecto del kind
base_url = ""           # vacío = el valor por defecto del kind (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # dónde se guarda la clave de API; nunca la clave
command = ""            # solo local_agent: el programa exacto ("claude", un alias, un script envoltorio, una ruta)
harness = ""            # solo local_agent: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; vacío = se infiere de `command`
args = []               # solo local_agent, p. ej. ["-p", "--model", "haiku"]
run_mode = "headless"   # solo local_agent: headless (predeterminado) | terminal (la pantalla interactiva del agente en un terminal virtual)
terminal_args = []      # solo local_agent: los argumentos del modo terminal (args conserva el conjunto sin interfaz)
workdir = "default"     # solo local_agent: default | dedicated | repository (default = carpeta dedicada en modo terminal, la carpeta de GitPoulpi en modo sin interfaz)
timeout_secs = 0        # solo local_agent: segundos antes de detener el agente; 0 = 120 sin interfaz, 180 terminal

[ai.profiles.env]       # solo local_agent, opcional: variables definidas solo para ese proceso
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = una de las propias variables de GitPoulpi
```

`harness` elige las sugerencias que ofrece Ajustes > IA (argumentos sin interfaz,
opciones, opción y lista de modelos, variables de entorno) con independencia de
`command`; ambas claves se omiten del archivo cuando están vacías. Los valores de
entorno nunca se registran y se ocultan en Ajustes cuando parecen secretos.

Ajustes > IA ofrece presets para `harness`/`command`/`args`/`env` (las CLI de agentes habituales, con
sus opciones sin interfaz, opción de modelo y variables de entorno útiles) y para `kind`/`base_url`/`model` (los
proveedores HTTP alojados y locales); consulta [IA > Configurar la IA](ai.md#configurar-la-ia).

Se crea un perfil llamado *Default* cuando no hay ninguno. Los antiguos archivos con
`[[ai.presets]]` / `[ai.defaults]` se migran al cargar y se conservan en
`[[ai.legacy_presets]]`. Todo lo demás: [Asistencia de IA](ai.md).

## `[repos]`, `[session]`

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `repos.clone_root` | `""` | Dónde empieza el diálogo Clonar; vacío = `%USERPROFILE%\source\repos` o `~/src`. |
| `repos.clone_start_source` | `"last"` | La fuente con la que se abre el diálogo Clonar: `last` (por defecto, o vacío) = la que mostraba al cerrarse por última vez, `url` = siempre Clonar con URL, o el id de un perfil de integración (`id` en su entrada `[[integrations]]`). Un perfil que ya no existe, está desactivado o no está conectado vuelve a Clonar con URL. La última fuente en sí es estado, se guarda en `clone-source.toml` en la carpeta de configuración, no aquí. |
| `repos.browse_root` | `""` | Dónde se abre Examinar; vacío = la última carpeta elegida, luego la carpeta personal. |
| `repos.show_hidden` | `false` | El selector de carpetas muestra las carpetas ocultas (`Alt+H` lo alterna y lo guarda). |
| `repos.show_siblings` | `false` | El árbol izquierdo del selector de carpetas también lista las demás carpetas de cada nivel abierto, como una jerarquía real (`Alt+S` lo alterna y lo guarda). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Dónde guarda GitPoulpi lo que recuerda de un repositorio (filtros de refs, estado de plegado, el flujo de trabajo personal que sustituye al compartido, la caché de alojamiento): `in_git_dir` = `<git dir>/gitpoulpi` (compartido por todos los worktrees, nunca aparece en `git status`), `in_worktree` = `<repo>/.gitpoulpi` (el único sitio donde un equipo puede hacer commit de `workflow.toml`), `user_data` = `<carpeta de datos del SO>/repos/<nombre>-<id>` (`%APPDATA%\GitPoulpi\data` en Windows, `$XDG_DATA_HOME/gitpoulpi` en Linux, `~/Library/Application Support/GitPoulpi` en macOS). El valor antiguo `".gitpoulpi"` sigue significando `in_worktree`. Cambiarlo no devuelve nada a su sitio: los datos que se encuentran en un `<repo>/.gitpoulpi` heredado se trasladan al sitio elegido la primera vez que hacen falta. |

## `[log]` (el registro de la aplicación)

Lo que muestra la pestaña «Aplicación» del Registro de actividad y lo que cita «Copiar diagnóstico». Detalles: [Cuando algo falla](troubleshooting.md#cuando-algo-falla).

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `log.level` | `"info"` | La línea más detallada que se registra: `error`, `warn`, `info`, `debug` o `trace`. El cuadro de nivel del Registro de actividad lo cambia (y lo guarda aquí). |
| `log.retention_days` | `7` | Días de archivos de registro que se conservan, el de hoy incluido: de 1 a 3650, diez años (un valor mayor o menor se ajusta al límite). Siempre es un número de días, sea cual sea la unidad en la que Ajustes lo muestre. Los archivos más antiguos se borran al iniciar GitPoulpi. El archivo de un día también está limitado por `log.max_file_mb`, así que el peor caso es de unos `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | La unidad en la que Ajustes muestra `log.retention_days`: `days`, `weeks`, `months`, `years` o `auto`. Solo de visualización: nunca cambia cuánto tiempo se conservan los archivos. Una semana son 7 días, un mes son 30 días (no un mes de calendario, para que sean los mismos días en cualquier momento) y un año son 365 días. `auto`, y una configuración escrita antes de que existiera esta clave, elige la unidad más grande que divide los días de forma exacta (14 días se leen «2 semanas», 45 días «45 días»). Una unidad que no divide los días (`retention_days = 10` con `weeks`) se ignora y se muestran los días. Ajustes escribe las dos claves; un GitPoulpi más antiguo ignora la unidad y sigue leyendo los días. |
| `log.max_file_mb` | `5` | El archivo de un día se rota a una copia `.old` cuando alcanza este tamaño, así que un día nunca ocupa más del doble. |
| `log.max_file_unit` | `"auto"` | La unidad en la que Ajustes muestra el tamaño: `mib`, `gib` (1024 MiB) o `auto`. Solo de visualización: el tamaño son siempre `max_file_mb` MiB, de 1 a 1024. |
| `log.timings` | `true` | La pestaña Operaciones de git del Registro de actividad muestra cuánto tardó cada operación (`Push - 123 ms`: abrir un repositorio, actualizar, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). La ventana mide las duraciones, desde la petición hasta la respuesta del daemon, así que incluyen el viaje de ida y vuelta por IPC. Desactivado, oculta las duraciones y las entradas de las operaciones correctas. Los fallos siempre se listan. |
| `log.extended` | `false` | «Registro ampliado»: la pestaña Operaciones de git también lista las operaciones en segundo plano (la actualización periódica que consulta el estado, el auto-fetch) con sus duraciones. Siempre se escriben en el registro de la aplicación con nivel `debug`. |
| `log.git_timings` | `false` | «Mostrar los tiempos de git en el registro de actividad»: cada llamada a git de la ventana aparece con el backend que la ejecutó (`git2`: libgit2, con el git del sistema detrás para lo que libgit2 no hace; `system`: el git del sistema; `wsl`: git en WSL), cada proceso git con el git que lo ejecutó (`system git` o `wsl`), sus argumentos y su duración, el tiempo dentro del proceso, la operación a la que pertenece y el viaje de ida y vuelta. Cada llamada es una línea del registro de la aplicación (la pestaña Aplicación del registro de actividad); la pestaña Operaciones de git recibe una entrada por acción (sus llamadas) y una por actualización tras una acción (el tiempo desde la respuesta de la acción hasta el redibujado, repartido entre la espera, las lecturas y el dibujo, y luego cada lectura). La duración de un proceso llega hasta el inicio del siguiente, así que incluye la lectura de su salida. Se aplica al instante. |
| `log.commit_count` | `"system-git"` | Cómo averigua la barra de estado el total de `cargados / total`. `"system-git"` ejecuta `git rev-list --count` (un proceso, lo más rápido en un equipo normal: git lee el archivo commit-graph). `"libgit2"` cuenta en el propio proceso con un revwalk de libgit2 y no lanza nada: elígelo donde iniciar un proceso es lento; con 50 000 commits tarda unos 200 ms en segundo plano en lugar de 12 ms, pero no se inicia ningún proceso. `"off"` nunca cuenta: la barra muestra solo los commits cargados. Se aplica al instante. Un recuento filtrado por ruta siempre usa el git del sistema. |
| `log.use_mailmap` | `true` | Muestra cada autor con el nombre que le dan el `.mailmap` del repositorio (y `mailmap.file`) en el Log, en el blame y en el historial de archivos: el daemon pide a git `%aN`/`%aE` (el backend de sistema) o aplica él mismo los mismos archivos (el backend libgit2), así que la respuesta es idéntica. Los commits guardados no cambian y no se reescribe nada. Buscar en el Log por autor coincide con los nombres tal como se muestran. Se aplica en vivo; el Log lo relee en su sondeo de 2 s. |

Los archivos son `gitpoulpi-YYYY-MM-DD.log` en la carpeta de estado del SO (`~/.local/state/gitpoulpi/logs` en Linux; `<cache>\logs` en Windows y macOS; `<config>/cache/logs` con `GITPOULPI_CONFIG_DIR`). Los tokens, las contraseñas y las cabeceras `Authorization` se ocultan antes de escribir nada.

## `[rewrite]` (reescritura del historial)

Lo que protegen `gitpoulpi rewrite` y el editor de reescritura del historial. Detalles: [Reescribir el historial](history-rewrite.md).

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Ramas (nombres, o patrones donde `*` coincide con cualquier texto) que una reescritura deja en paz cuando ya están publicadas, salvo que la ejecución las indique (`--include-protected RAMA`; `--include-all-protected` para el push; la casilla de cada rama en el editor). Se suman a las bases que el `workflow.toml` de un repositorio marca como `protected`. El push de una reescritura las omite igual. Es la protección propia de GitPoulpi: la protección de ramas del host sigue decidiendo si el push forzado se acepta. Se lee en vivo: la siguiente vista previa respeta el cambio. |
| `rewrite.external_scripts` | `["shell"]` | Qué lenguajes de script externo puede usar la regla Script: cualquiera de `"shell"` (bash o sh; pwsh o powershell para scripts de PowerShell), `"python"`, `"lua"` (un Lua instalado; el Lua integrado siempre está activo y no necesita entrada). **Un script externo no está aislado: se ejecuta con tus permisos.** Un lenguaje que no figura aparece atenuado en el editor y la CLI, MCP y el daemon lo rechazan (`scripts_disabled`). Aunque figure, un script externo que viene del repositorio o de una receta compartida solo se ejecuta después de que le des confianza (`gitpoulpi rewrite script trust FILE`, o la pregunta del editor); la confianza se asocia al hash del contenido del script, así que un script modificado vuelve a preguntar. Activa Python editando `config.toml` (una lista no se puede fijar con `config set`): `[rewrite]` y luego `external_scripts = ["shell", "python"]`. Se lee en vivo. |
| `rewrite.script_timeout_ms` | `5000` | Cuánto tiempo tiene un script externo para responder a un commit. Si se agota, se mata todo el árbol de procesos y la reescritura falla (`script_failed`, con el nombre del commit); no se ha movido nada. `0` se interpreta como el valor por defecto. Ajustes acepta de 1 a 600000 (diez minutos). Se lee en vivo. |
| `rewrite.script_timeout_unit` | `"auto"` | La unidad en la que Ajustes muestra el límite de tiempo: `milliseconds`, `seconds` o `auto`. Solo de visualización: el límite son siempre `script_timeout_ms` milisegundos. Ajustes acepta de 1 a 600000 (diez minutos); `0` se sigue leyendo como el valor por defecto. Se lee en vivo. |
| `rewrite.script_total_timeout_s` | `3600` | Cuánto puede tardar en total una pasada de un script externo. `0` se interpreta como el valor por defecto. Ajustes acepta de 1 a 86400 (un día). Se lee en vivo. |
| `rewrite.script_total_timeout_unit` | `"auto"` | La unidad en la que Ajustes muestra el límite de tiempo: `seconds`, `minutes`, `hours` o `auto`. Solo de visualización: el límite son siempre `script_total_timeout_s` segundos. Ajustes acepta de 1 a 86400 (un día); `0` se sigue leyendo como el valor por defecto. Se lee en vivo. |

## `[search]` (la búsqueda en el espacio de trabajo)

Qué recorre `gitpoulpi search` (y su herramienta MCP). Detalles: [Espacios de trabajo y búsqueda en la CLI](cli-reference.md#espacios-de-trabajo-y-búsqueda).

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `search.commit_limit` | `200000` | Commits (los más recientes primero, sobre todas las ramas, ramas remotas y tags) cuyos mensajes conserva en memoria el índice de búsqueda por repositorio, unos 100 bytes más el mensaje cada uno. Un historial mayor se corta ahí y la respuesta dice que es `partial`. `0` desactiva la búsqueda de commits (las ramas, tags, stashes y worktrees se siguen buscando). Se lee en vivo: la siguiente búsqueda respeta un cambio. |

## `[updates]` (buscar una versión más reciente)

Lo que hace el chip de versión de la barra de título con las versiones más recientes. Detalles: [Actualizaciones](updates.md).

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` pregunta a GitHub una vez al día, en segundo plano, si hay una versión más reciente, y convierte el chip de versión en `vX.Y.Z disponible`. `"auto"` además descarga y prepara la actualización por sí solo cuando esta compilación procede de un paquete de versión (aun así pregunta antes de reiniciar); en cualquier otra compilación se comporta como `"notify"`. `"off"` nunca hace ninguna petición. Se aplica al instante. |
| `updates.channel` | `"stable"` | `"stable"` solo considera versiones finales; `"prerelease"` también ofrece versiones candidatas (`-rc.1`). Se aplica al instante. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | El `owner/name` de github.com cuyas versiones se comprueban. Mientras ese repositorio sea privado, GitHub responde 404 salvo que haya un token guardado para github.com (Ajustes > Integraciones); sin él, la comprobación falla en silencio y escribe una línea en el registro de la aplicación. |

Un administrador puede fijar `mode`, `channel` (como `release_channel`) y `repo`, además de algunas opciones de actualización más, en un archivo de política para todo el equipo o en el registro de Windows. Una clave que fija la política gana a `config.toml` y aparece en Ajustes como **Fijado por tu administrador**. `mode` en la política es un techo: puedes elegir un valor menor, nunca mayor. Consulta [Distribución en empresas](enterprise-distribution.md#el-archivo-de-política-y-el-registro).

## `[privacy]` (archivos sensibles)

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Patrones de ruta al estilo gitignore. Un patrón sin `/` coincide con el nombre de archivo a cualquier profundidad, uno con `/` con la ruta completa (un `/` inicial lo ancla en la raíz); `*` y `?` se quedan dentro de una carpeta, `**` cruza carpetas; un `!` vuelve a permitir lo que coincidió con un patrón anterior y gana la última coincidencia; se ignoran las mayúsculas. Lo usan la protección de stage y `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Hacer stage de un archivo que coincide con un patrón, o cuyo contenido tiene un secreto reconocido, pregunta antes (TUI), se rechaza salvo que se dé `--allow-sensitive` (CLI) o salvo que `mcp.allow_sensitive_staging` deje al agente pasar `allow_sensitive` (MCP). Se leen archivos de texto de hasta 1 MiB cada uno y 32 MiB en total; los archivos binarios solo se comparan por nombre. Consulta [Stage y commit](staging-and-committing.md#archivos-sensibles). |

## `[conflict_prevention]` (listas de ramas base)

Las ramas que la detección proactiva de conflictos puede tomar como base de la rama actual son una lista de patrones (consulta [Resolver conflictos de merge](merge-conflicts.md#prevención-de-conflictos)). Las listas pueden tener nombre y compartirse; Ajustes > Prevención de conflictos las edita.

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `conflict_prevention.default_list` | `""` | El nombre de la lista que usa un repositorio cuando no tiene una propia. Vacío, o un nombre que ninguna lista tiene, significa el `**` integrado (todas las ramas). Se vuelve a leer en cada comprobación, así que un cambio se aplica a los repositorios abiertos sin reiniciar. |
| `conflict_prevention.lists` | ninguna | Las listas con nombre, una tabla cada una: `[conflict_prevention.lists.release]` con `patterns = ["origin/release/**", "!origin/release/old"]`. Un `patterns` vacío permite todas las ramas. Editar una lista se aplica a todos los repositorios que la siguen. |

La lista que sigue un repositorio está en su `repo-state.toml` (abajo). Precedencia: los patrones propios del repositorio, luego la lista con nombre que sigue, luego `default_list` y por último `**`.

## `[installation]` (una entrada por cada GitPoulpi de este equipo)

Varias instalaciones pueden compartir un mismo `config.toml` (un paquete, una copia de desarrollo, una compilación con cargo, un archivo descomprimido). Cada una se identifica por su carpeta (un id hexadecimal de 16 dígitos) y guarda su propio aspecto y sus nombres en `[installation.settings.<id>]`, de modo que el color o los alias de una nunca cambian los de otra. Nadie es la instalación principal hasta que eliges una; la principal se queda con los nombres de lanzador `GitPoulpi` a secas y con las claves compartidas `ui.logo_color`, `ui.command_alias` y `ui.command_alias_add`, que leen las compilaciones anteriores. Lo escribe el propio GitPoulpi (y `set_installation_in_file`), no `config set`.

| Clave | Por defecto | Valores y efecto |
|---|---|---|
| `installation.primary` | ausente | El id de la instalación principal. Ausente: ninguna. |
| `installation.settings.<id>` | ninguna | Una tabla por instalación: `path` (su carpeta, que se actualiza si se mueve), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informativo), `name` (el nombre del lanzador, `GitPoulpi (<label>)`, fijado en el primer arranque), `desktop_name` (el nombre del lanzador del programa de escritorio; vacío: `GitPoulpi Desktop`, numerado `GitPoulpi Desktop 2` cuando otra instalación ya lo tiene, calculado y nunca guardado), `name_with_version` (desactivado por defecto; activado, añade `<major>.<minor>` al nombre, `GitPoulpi Desktop 1.5` para el escritorio), `logo_color` (el color del pulpo de la interfaz de terminal), `desktop_logo_color` (el color del pulpo del programa de escritorio, elegido en su ventana Acerca de o en sus Ajustes; vacío: lleva `logo_color` hasta el primer cambio del color del terminal y luego conserva el suyo: lo que se elige en un programa nunca vuelve a pintar el otro), `command_alias`, `command_alias_add`, `folder_menu_submenu` (vacío: la entrada del menú de carpetas está en la raíz), `env` (vacío: su propio id; las instalaciones que comparten un nombre comparten daemons, sesiones e historial de deshacer), `mcp_bind` (vacío: `mcp.bind`). Un valor vacío recurre a `ui.*` en la principal y, si no, al valor por defecto del tipo (una copia de desarrollo lleva `sun`). |

## `[[sequences]]`

Secuencias de acciones con nombre: una lista de comandos de la paleta que se ejecutan uno tras otro
(por ejemplo Backup: stage de todo, escribir el mensaje con la IA, commit,
push). Una tabla por secuencia, con sus pasos como `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # el slug: su clave en [keybindings.sequence] y su nombre en la CLI
name = "Backup"                  # tu texto, nunca se traduce
description = "Stage, commit con un mensaje de la IA, push"   # opcional
scope = "installation"           # installation (por defecto) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # el id de la instalación; se define con scope = "installation"

[[sequences.steps]]
run = "stage_all"                # un id de comando de la paleta

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # una plantilla: ${branch} ${date} (aaaa-mm-dd) ${time} (hh-mm) ${n} (primer número libre)
open_tab = true
```

| Clave | Significado |
|---|---|
| `scope` | `installation`: solo la ve la instalación cuyo id es `owner`. `machine`: todas las instalaciones que comparten este `config.toml`. `repo`: se guarda en el repositorio, en `.gitpoulpi/sequences.toml` (la misma forma `[[sequences]]`), solo es visible allí y solo después de que confíes en ese archivo, porque un archivo versionado contiene comandos de otra persona. |
| `steps[].run` | Un id de comando de la paleta, el nombre en snake_case que se muestra en `[keybindings.palette]`. Solo se acepta una lista fija de permitidos: stage, commit, stash push, nueva rama / tag, fetch, pull, push (y las variantes push a todos, pull de todas, push de tags), los comandos del mensaje de la IA y del compositor de commits, crear un worktree, abrir una pestaña o un terminal, y push forzado con lease. Los comandos destructivos (descartar, reset, eliminaciones, quitar un worktree, stash drop, reescritura del historial, salir, Ajustes) y otras secuencias no pueden ser pasos. Un paso que esta versión no conoce se conserva en el archivo y se indica. |
| `steps[].pause` | `default`: el paso se detiene en su diálogo habitual cuando necesita datos. `always`: se detiene antes y pide continuar. `never`: no se detiene nunca; entonces el paso necesita las opciones que su diálogo habría pedido (un `name` para una rama o un worktree nuevos). El push forzado con lease no puede ser `never`. |
| `steps[].options` | Respuestas por paso: `name` (rama, tag o worktree nuevos), `branch` (worktree desde una rama elegida), `open_tab` (abrir el worktree nuevo en una pestaña), `message` (commit), `label` (entrada de Abrir en), `profile` (perfil de agente). |
| como máximo 32 pasos | Una secuencia tiene entre 1 y 32 pasos. |

Las claves desconocidas de una secuencia o de un paso se conservan cuando GitPoulpi reescribe el
archivo. Los ids duplicados entre las secuencias que puedes ver se indican. Enlaza una con
`[keybindings.sequence] <id> = "<atajo>"`, por ejemplo
`backup = "Ctrl+G b"`.
