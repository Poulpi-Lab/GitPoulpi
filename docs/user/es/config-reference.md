[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · **Español** · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Referencia de configuración

Qué archivo de configuración contiene qué, dónde están los archivos y cómo se elige un valor. Cada clave, su valor por defecto y lo que hace están en la página de su archivo: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) y [`desktop.toml`](desktop-toml.md). Rara vez
necesitarás editar un archivo a mano: la [pantalla de Ajustes](settings.md) (`Ctrl+,`) los escribe
a medida que cambias cosas, y `gitpoulpi config set` también.

## Dos archivos: `config.toml` y `tui.toml`

Los ajustes viven en dos archivos de la misma carpeta.

| Archivo | Contiene |
|---|---|
| `config.toml` | Todo lo común a cualquier forma de usar GitPoulpi: repositorios, cuentas e integraciones, comportamiento de git, IA, MCP, actualizaciones, instalaciones, herramientas externas y las pocas claves `[ui]` que se listan en [`[ui]` en `config.toml`](config-toml.md#ui-en-configtoml). |
| `tui.toml` | Los ajustes de interfaz de la interfaz de terminal: la mayor parte de `[ui]` (tema, disposición, columnas, visualización de diffs e imágenes, idioma, opciones del ratón y del terminal, ...), toda la tabla `[keybindings]` y `merge.side_by_side_min_width`. Se listan en [`[ui]` en `tui.toml`](tui-toml.md#ui-en-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) y [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) tiene un tercer archivo, [`desktop.toml`](desktop-toml.md), en la misma carpeta:
su propia copia de las claves `[ui]` de cada interfaz y de `[keybindings]`, más unas pocas claves
suyas (tamaño de la ventana, zoom, barra de menús). Nunca lee ni escribe `tui.toml`. Consulta
[Ajustes: un archivo compartido y un archivo por interfaz](desktop.md#ajustes-un-archivo-compartido-y-un-archivo-por-interfaz).

- **Cómo aparece `tui.toml`.** GitPoulpi lo crea por sí mismo, como una copia de
  los ajustes de interfaz que hay en `config.toml`: cuando arranca la interfaz de
  terminal y `config.toml` existe, o en el primer cambio de un ajuste de interfaz.
  Con eso `config.toml` no se modifica nunca.
- **Una vez que existe, es la única fuente** de las claves que posee. Una clave
  que no menciona toma su valor por defecto, no el valor que un `config.toml`
  antiguo aún pueda tener para ella. Para restablecer una clave así, quítala de
  `tui.toml`.
- **Un GitPoulpi más antiguo** instalado junto a este sigue leyendo su propio
  `config.toml` completo. Un ajuste cambiado después en la versión antigua no lo
  recoge la nueva, y al revés.
- **En qué archivo está una clave.** `gitpoulpi config get <clave>` muestra el
  archivo en el campo JSON `file` (con `--json`), `gitpoulpi config set <clave> <valor>`
  escribe en él, y `gitpoulpi config path` muestra `path` (`config.toml`) y
  `tui_file` (`tui.toml`). `gitpoulpi config get`, `set` y las variables
  `GITPOULPI_UI_*` mantienen los mismos nombres de clave (`ui.theme`) sea cual
  sea el archivo que contiene la clave; una variable sigue ganando a ambos
  archivos.
- **Instalaciones.** El aspecto de una instalación que no es la principal se queda
  en su entrada `[installation.settings.<id>]` de `config.toml` (ver
  [`[installation]`](config-toml.md#installation-una-entrada-por-cada-gitpoulpi-de-este-equipo)).

## Dónde está y cómo se elige un valor

| | |
|---|---|
| Archivo | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), y `tui.toml` y `desktop.toml` junto a él. `gitpoulpi config path` los muestra. |
| Otra carpeta | `GITPOULPI_CONFIG_DIR=<dir>` mueve toda la carpeta de configuración (los archivos, `sessions/`, los archivos de puerto del daemon): una instalación portátil, una prueba, o un agente mantenido lejos de tus propios ajustes. |
| Precedencia | valor por defecto integrado, luego `config.toml` (`tui.toml` para las claves que posee), luego la variable `GITPOULPI_*`, luego una opción de línea de comandos. Gana la última de esa lista. Un valor incorrecto (una opción mal escrita en el archivo, una variable errónea) es un error, nunca se ignora en silencio. |
| Variables | Pon la clave en mayúsculas y cambia los puntos por guiones bajos: `general.auto_prune` es `GITPOULPI_GENERAL_AUTO_PRUNE`. Solo para las claves que GitPoulpi realmente lee (no las marcadas *no se usa* en las páginas de [`config.toml`](config-toml.md) y [`tui.toml`](tui-toml.md), ni listas como `ui.log_columns_hidden`). |
| Opciones | `--backend git2\|system` fija el backend de git principal (`git_backend.main`) de un daemon que inicie ese comando, digan lo que digan los archivos. |
| Tokens y claves | Nunca en este archivo. Los tokens de alojamiento y las claves de API de IA van al gestor de credenciales de tu sistema (Git Credential Manager, libsecret / `pass`, Keychain); el archivo solo guarda una referencia (`token_ref`). Sin gestor, guardar un token falla con un mensaje y el token dura solo la sesión. |

```
gitpoulpi config path                          # el archivo, y si ya existe
gitpoulpi config get general.auto_stash        # el valor, la capa de la que viene (default/file/env/flag), y si algo lo lee
gitpoulpi --json config get ui                 # una sección entera
gitpoulpi config set general.auto_stash always # se comprueba contra el esquema y luego se escribe
```

`config set` mantiene el archivo escueto (solo las claves que alguien ha fijado) y
conserva las claves por las que no se le ha preguntado, pero elimina los comentarios.
Rechaza listas y tablas enteras, salvo `keybindings.*` (varios atajos separados por
espacios; vacío los desasigna). Edita `[[profiles]]`, `[[integrations]]` y
`[[ai.profiles]]` en Ajustes o a mano.

## Ajustes por repositorio: `.gitpoulpi/repo-state.toml`

Se guarda dentro del repositorio; la carpeta se ignora a sí misma (un `.gitignore` con `*`), así que
nunca aparece como un cambio. Lo escriben la TUI y la CLI; rara vez lo editarás.

| Clave | Qué es | Se fija con |
|---|---|---|
| `[preferences] encoding` | Anula aquí `git.default_encoding` | Ajustes > Git y codificación |
| `[preferences] lfs_enabled` | Anula aquí `git.lfs_enabled` | Ajustes > Git y codificación |
| `[preferences.git_backend]` | `main` y `[preferences.git_backend.operations]`: las elecciones de backend de git propias de este repositorio, con la forma de [`[git_backend]`](config-toml.md#git_backend-qué-implementación-hace-el-trabajo-de-git); se imponen a las globales | Ajustes > Git y codificación (**Backend de git**, el principal) |
| `[preferences] profile` | El id de `[[profiles]]` que firma aquí los commits; ausente significa `general.active_profile` | el combobox de perfil de la barra de herramientas, **Repositorio: Cambiar perfil...** |
| `[preferences] autocrlf`, `eol` | *Aún no se usan* | Ajustes > Git y codificación |
| `[preferences] push_after_commit` | Hacer push de la rama a su upstream después de cada commit (desactivado si falta) | Ajustes > Ajustes del repositorio > Commit |
| `[preferences] skip_hooks_by_default` | La casilla Omitir hooks del formulario de commit empieza marcada (desactivado si falta) | Ajustes > Ajustes del repositorio > Commit |
| `[preferences] squash_merge` | El merge de una rama local hace squash: deja los cambios en stage, sin commit de merge (desactivado si falta) | Ajustes > Ajustes del repositorio > Opciones de merge |
| `[preferences] template_apply`, `template_strip_comments` | Rellenar con la plantilla un formulario de commit vacío; quitar las líneas de comentario `#` al hacer el commit (ambos desactivados si faltan) | Ajustes > Ajustes del repositorio > Plantilla de mensaje |
| `[preferences] conflict_detection` | Detección proactiva de conflictos de este repositorio; si falta, sigue `general.conflict_detection` | Ajustes > Ajustes del repositorio > Prevención de conflictos |
| `[preferences] conflict_base_branches` | Los patrones de Ramas base propios del repositorio, uno por línea (se siguen usando como **Lista propia**) | Ajustes > Ajustes del repositorio > Prevención de conflictos |
| `[preferences] conflict_base_source` | De dónde vienen las Ramas base: `default` (la lista predeterminada global), `list` (`conflict_base_list`) u `own` (`conflict_base_branches`). Si falta: los patrones propios si los hay, si no la lista predeterminada | Ajustes > Ajustes del repositorio > Prevención de conflictos |
| `[preferences] conflict_base_list` | La `[conflict_prevention.lists.<name>]` que sigue este repositorio cuando el origen es `list`; una lista eliminada vuelve a la predeterminada | Ajustes > Ajustes del repositorio > Prevención de conflictos |
| `[preferences] merge_fast_forward` | Anula aquí `git.merge_fast_forward`: `never`, `allowed` u `only` | Ajustes > Ajustes del repositorio > Opciones de merge |
| `[preferences] default_push_targets` | Los remotos a los que una rama nueva también hace push, copiados en la rama cuando recibe su primer upstream | Ajustes > Ajustes del repositorio > Git y codificación; ver [Varios remotos](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Los valores propios de este repositorio para las claves de `[ai.review]` y `[ai.hosting_reply]`; las claves ausentes heredan las globales | Ajustes > Ajustes del repositorio > IA |
| `commit-template.txt` (un archivo junto a `repo-state.toml`) | La plantilla de commit; el `commit.template` de git apunta a él | Ajustes > Ajustes del repositorio > Plantilla de mensaje |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: las instrucciones de IA de este repositorio | Ajustes > Ajustes del repositorio > IA |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` para una acción aquí | Ajustes > Ajustes del repositorio > IA |
| `default_remote` | El remoto que usan Push/Pull/Fetch de un clic | menú de remotos, `gitpoulpi remote default <name>` |
| `hosting_integration` | El perfil de `[[integrations]]` fijado aquí | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | El proyecto del proveedor que leen las listas de PR / issues, como `{ integration, project, filter }`. `filter` es opcional: una cláusula extra nativa del proveedor (un fragmento JQL de Jira, una condición WIQL de Azure, nombres de listas de Trello) unida con AND a la consulta de la lista; GitHub y GitLab lo ignoran. | secciones de la barra lateral, `gitpoulpi hosting link` |
| `ref_visibility` | Refs ocultas / en solo | barra lateral Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remotos ocultos del grafo enteros (todas sus ramas, también las que se obtengan después) | el ⊙ y el menú del remoto, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Secciones de la barra lateral y carpetas de ramas y de tags contraídas. `[folds]` también guarda `status_folders` (carpetas contraídas de los árboles de archivos Unstaged / Staged) y `commit_folders` (carpetas contraídas del árbol de archivos cambiados de un commit, igual para todos los commits), cada uno limitado a 500 rutas, descartando primero las más antiguas | la barra lateral, los árboles de archivos |
| `hosting_post_as`, `hosting_identity` | El nombre con el que se publican aquí los mensajes al host (anula `general.hosting_post_as`), y el login que se aprende del primer mensaje publicado con un token de bot cuando no hay ninguno definido | Ajustes > Ajustes del repositorio > SSH y credenciales; ver [Conversaciones](conversations.md#publicar-como) |
| `assignment_blocked` | No se puede asignar nada desde GitPoulpi en los issues y pull requests de este repositorio | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Las etiquetas que son las columnas del tablero de issues en un host sin flujo de trabajo, en el orden del tablero | el botón **Columnas** del tablero |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Lo último que leíste de cada conversación (el resto aparece sin leer), si se muestran los eventos del sistema, y los comentarios que publicó esta instalación (los que un bot puede editar o borrar) | los escribe la vista de conversación |
| `reviews` | El estado local de la revisión en la app por solicitud: comentarios pendientes, archivos vistos | lo escribe la vista de revisión |
| `pending_auto_stash` | Un stash que GitPoulpi hizo y aún no ha devuelto | lo escribe el daemon; ver [Auto-stash](log-and-history.md#auto-stash) |

## Otras variables de entorno

| Variable | Efecto |
|---|---|
| `GITPOULPI_CONFIG_DIR` | La carpeta de configuración (ver arriba). |
| `GITPOULPI_TOKEN_<ID>` | Un token de alojamiento para el perfil `<ID>`, con prioridad sobre el guardado (CI, uso puntual). |
| `GITPOULPI_GIT` | El ejecutable `git` a usar (por defecto: `git` del `PATH`; en Windows el verdadero `mingw64\bin\git.exe` tras el shim `cmd\git.exe` de Git for Windows, que ahorra un proceso por llamada). |
| `GITPOULPI_LANG=fr` | El idioma de la interfaz, con prioridad sobre `ui.language` (cualquier valor de `ui.language`; `qps` es un pseudo-idioma para traductores). Un valor desconocido o vacío se ignora. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Ninguna imagen, diga lo que diga la configuración. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Indicaciones de resolución de imagen (tamaño de celda en píxeles; sobremuestreo, 2 por defecto, `1` ahorra CPU). |
| `GITPOULPI_NO_BROWSER=1` | Nunca lanza un navegador web (la URL se muestra igualmente). |
| `GITPOULPI_TIMING=1` | Escribe los tiempos de las peticiones en `gitpoulpi-timing.log` en la carpeta temporal (informes de rendimiento). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | No espera a Enter tras salir la TUI por un error. |
