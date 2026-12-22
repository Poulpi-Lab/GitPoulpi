[English](../../README.md) · [Čeština](README.cs.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português (Brasil)](README.pt-BR.md) · [Português (Portugal)](README.pt-PT.md) · [Русский](README.ru.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [Українська](README.uk.md) · [简体中文](README.zh-CN.md)

# GitPoulpi

<p align="center"><img src="../../assets/logo/gitpoulpi-512.png" alt="Der GitPoulpi-Oktopus" width="128"></p>

**Ein Git-Client für das Terminal, der sich wie eine Desktop-App anfühlt.**
GitPoulpi bietet einen vollständigen Commit-Graphen, den Sie anklicken, ziehen
und per Rechtsklick bedienen, eine tastaturorientierte Befehlspalette, die jede
Funktion erreicht, die Anbindung an Code-Hosting-Dienste (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket, Gerrit; in der Cloud oder selbst gehostet) und Issue-Tracker (Jira, Trello, Linear, YouTrack, Redmine oder ein Ordner mit Markdown-Notizen) sowie dieselben
Operationen als skriptbare CLI und als MCP-Server, damit ein KI-Agent es
genauso bedienen kann wie Sie. GitPoulpi ist von GitKraken inspiriert und
vollständig in Rust neu geschrieben: native Binärdateien, sparsam bei Speicherplatz und Arbeitsspeicher, kein Electron, kein Konto, keine Telemetrie. Es läuft in Ihrem Lieblingsterminal ([welches?](../../docs/user/de/terminals.md)), denn manche von uns leben darin. Für alle anderen gibt es [GitPoulpi Desktop](../../docs/user/de/desktop.md): derselbe Client in einem eigenen nativen Fenster.

![GitPoulpi zeigt den Commit-Graphen mit Branches, Tags und einem Stash, links die Refs-Seitenleiste, rechts die Änderungen mit dem Commit-Formular](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/hero.png)

- **Maus und Tastatur, gleichberechtigt.** Klicken, doppelklicken, rechtsklicken
  und Refs per Drag & Drop auf Commits ziehen; oder `Ctrl+P` drücken und
  tippen, was Sie wollen. Jede Mausgeste hat ihr Tastatur-Gegenstück, und jeder
  Befehl steht in der Palette.
- **Ein echter Commit-Graph.** Branches, Merges, Tags, Stashes und die
  Arbeitskopie in einem scrollenden Log, in Terminals mit Bildunterstützung als
  Pixel gezeichnet, sonst als Zeichen. Viele dunkle und helle Farbdesigns,
  Autoren-Avatare, Suche.
- **Präzise stagen.** Stagen, unstagen oder verwerfen Sie eine Datei, einen
  Ordner, einen Hunk oder eine einzelne Zeile direkt im Diff. Inline oder
  nebeneinander, mit Minimap.
- **Verlauf sicher bearbeiten.** Jeden Commit umformulieren oder ändern
  (Nachricht, Autor, Daten), interaktiv rebasen mit einer Prüfansicht, viele
  Commits auf einmal umschreiben, mit Vorschau und einem einzigen Rückgängig,
  mehrere Commits cherry-picken, Fast-Forward, Worktrees und Patches erstellen.
- **Hosting und Issue-Tracker eingebaut.** Pull und Merge Requests durchsuchen, auschecken und erstellen (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket) sowie Gerrit-Changes prüfen. Issues, Work Items und Karten durchsuchen und erstellen (auch Jira, Trello, Linear, YouTrack, Redmine und lokale Markdown-Notizen), auf Wunsch auf einem Kanban-Board. Aus Ihrem Konto klonen und SSH-Schlüssel verwalten.
- **CLI und MCP für Agenten.** `gitpoulpi <Befehl> --json` deckt alles ab, was
  die Oberfläche kann, und `gitpoulpi mcp serve` stellt es als MCP-Tools bereit. Ein
  Hintergrund-Daemon pro Repository hält jede Oberfläche aktuell und
  synchron.
- **Optionale KI, nie Pflicht.** Standardmäßig aus und ohne Konto: Bringen Sie
  Ihren eigenen API-Schlüssel oder eine lokale Agenten-CLI wie `claude -p`
  mit. Commit-Nachrichten erzeugen, Änderungen erklären, Pull-Request-
  Beschreibungen schreiben, Ihre Änderungen auf mehrere Commits verteilen und
  Regeln zum Umschreiben des Verlaufs entwerfen.
- **Git LFS, Submodule, Worktrees, Patches, Blame und Dateiverlauf,
  Bild-Diffs, ein eingebauter Editor.**

## Screenshots

| | |
|---|---|
| ![Der Log-Graph mit der Spurpalette Material und Zeilentönung](../../docs/user/images/theme-material.png) **Der Commit-Graph**, hier mit der Spurpalette Material und Zeilentönung. | ![Ein Diff einer geänderten Datei mit den Schaltflächen Hunk stagen und Hunk verwerfen an jedem Hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/diff.png) **Der Diff**, mit Stagen und Verwerfen pro Hunk oder pro Zeile. |
| ![Die Befehlspalette, gefiltert nach dem Wort stash](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/palette.png) **Die Befehlspalette** (`Ctrl+P`) erreicht jeden Befehl. | ![Der Commit-Composer schlägt vier Commits für die Änderungen vor, bereit zur Prüfung](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/composer.png) **Der Commit-Composer** lässt von der KI vorgeschlagene Commits prüfen, bevor etwas committet wird. |
| ![Das Rechtsklick-Menü eines Commits mit den Aktionen Cherry-Pick, Revert, Reset, Rebase, Branch und Tag](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/context-menu.png) **Rechtsklick** auf alles zeigt seine Aktionen. | ![Die KI-Seite der Einstellungen mit Profilen, Anweisungen pro Aktion und dem Schalter zum Aktivieren](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-ai.png) **Die Einstellungen**, mit Suche, einschließlich der optionalen KI-Seite. |

Weitere Bilder mit Erklärungen finden Sie in der [Benutzerdokumentation](../../docs/user/de/README.md).

## Installation

Sie brauchen ein System-`git`; `git-lfs` ist optional.

### Linux und macOS (`install.sh`)

```
curl -fsSL https://github.com/Poulpi-Lab/GitPoulpi/releases/latest/download/install.sh | sh
```

### Homebrew (macOS, Linux)

```
brew install Poulpi-Lab/gitpoulpi/gitpoulpi
```

### apt (Debian, Ubuntu)

```
sudo install -d /etc/apt/keyrings
curl -fsSL https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi-archive-keyring.gpg | sudo tee /etc/apt/keyrings/gitpoulpi.gpg >/dev/null
sudo curl -fsSL -o /etc/apt/sources.list.d/gitpoulpi.sources https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi.sources
sudo apt update && sudo apt install gitpoulpi
```

### Scoop (Windows)

```
scoop bucket add gitpoulpi https://github.com/Poulpi-Lab/scoop-gitpoulpi
scoop install gitpoulpi
```

### Windows-Installer

Laden Sie `gitpoulpi-<version>-x86_64-pc-windows-msvc-setup.exe` aus dem
[neuesten Release](https://github.com/Poulpi-Lab/GitPoulpi/releases/latest)
herunter und führen Sie die Datei aus. Für Administratoren gibt es das MSI:

```
msiexec /i gitpoulpi-<version>-x86_64-pc-windows-msvc.msi /qn
```

### Docker

```
docker pull poulpilab/gitpoulpi
```

Siehe [In Docker ausführen](../../docs/user/de/docker.md).

### cargo

```
cargo binstall gitpoulpi-cli          # prebuilt
cargo install --locked gitpoulpi-cli  # compiles
```

### Release-Archiv

Laden Sie es aus dem
[neuesten Release](https://github.com/Poulpi-Lab/GitPoulpi/releases/latest)
herunter, entpacken Sie es und folgen Sie der darin enthaltenen `INSTALL.txt`.

### Aus dem Quellcode

```
git clone https://github.com/Poulpi-Lab/GitPoulpi.git
cd GitPoulpi
cargo build --release
```

Ein eigenes Release-Archiv, ein kleinerer Custom-Build und Hinweise je
Betriebssystem:
[docs/user/de/installation.md](../../docs/user/de/installation.md) und
[docs/user/de/custom-builds.md](../../docs/user/de/custom-builds.md).

## Schnellstart

```
cd path/to/your/repository
gitpoulpi
```

- `?` öffnet die Hilfe mit jeder Taste und Geste, `Ctrl+P` die Befehlspalette,
  `Ctrl+,` die Einstellungen, `q` beendet.
- Klicken Sie auf einen Commit, um seine Änderungen zu sehen; klicken Sie auf
  die oberste Zeile des Logs (die Änderungen), um Dateien zu stagen und zu
  committen.
- In einem Terminal, das es unterstützt (kitty, Ghostty, WezTerm, iTerm2 (und Windows Terminal und foot über Sixel)),
  wird der Graph als Pixel gezeichnet. In anderen (eine einfache
  Windows-Konsole, tmux) fällt er automatisch auf Zeichen zurück.

Die Schritt-für-Schritt-Version steht in [Erste Schritte](../../docs/user/de/getting-started.md),
und [der Rundgang durch die Oberfläche](../../docs/user/de/interface-tour.md) benennt
jeden Bereich des Bildschirms.

```
gitpoulpi --json status            # the CLI, scriptable
gitpoulpi --json log --limit 20
claude mcp add gitpoulpi -- gitpoulpi mcp serve   # give an AI agent the same tools
```

KI ist optional und standardmäßig aus: Schalten Sie GitPoulpis eigene KI unter
*Einstellungen > KI* ein ([KI-Unterstützung](../../docs/user/de/ai.md)); lassen Sie einen
externen Agenten GitPoulpi bedienen mit [MCP und Agenten](../../docs/user/de/mcp-and-agents.md)
(Berechtigungen, jedes Tool) und dem Agenten-Skill
[`skills/gitpoulpi/SKILL.md`](../../skills/gitpoulpi/SKILL.md).

## Dokumentation

Die vollständige Benutzerdokumentation beginnt bei **[docs/user/de/README.md](../../docs/user/de/README.md)**:

| | |
|---|---|
| [Erste Schritte](../../docs/user/de/getting-started.md) | Installieren, ein Repository öffnen, den ersten Commit machen |
| [Rundgang durch die Oberfläche](../../docs/user/de/interface-tour.md) | Jeder Bereich des Fensters, benannt |
| [Mit dem Log arbeiten](../../docs/user/de/log-and-history.md) | Graph, Refs, Branches, Tags, Stashes, Rebase, Cherry-Pick |
| [Staging und Committen](../../docs/user/de/staging-and-committing.md) | Status, Diff, Hunks und Zeilen, der Composer, der Editor |
| [Einstellungen](../../docs/user/de/settings.md) | Jede Seite und Option der Einstellungen |
| [KI-Unterstützung](../../docs/user/de/ai.md) | Die eingebaute KI konfigurieren, jede KI-Aktion, Datenschutz |
| [Hosting und Issue-Tracker](../../docs/user/de/hosting-integration.md) | GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket, Gerrit, Jira, Trello, Linear, YouTrack, Redmine: Tokens, ein Repository verknüpfen, Pull und Merge Requests |
| [CLI](../../docs/user/de/cli-reference.md) und [MCP](../../docs/user/de/mcp-and-agents.md) | Per Skript steuern oder von einem Agenten bedienen lassen (Berechtigungen, jedes Tool) |
| [Tastenkürzel](../../docs/user/de/keybindings.md) (und jeder Palettenbefehl), [Maus](../../docs/user/de/mouse-and-gestures.md), [Konfiguration](../../docs/user/de/config-reference.md), [LFS](../../docs/user/de/lfs.md), [Rückgängig](../../docs/user/de/undo-redo.md), [Fehlerbehebung](../../docs/user/de/troubleshooting.md) | Referenz und Hilfe |

Entwickler: [CLAUDE.md](../../CLAUDE.md) und `docs/architecture/overview.md`
beschreiben die Crates und den Entwurf; [CHANGELOG.md](../../CHANGELOG.md) listet auf,
was in jedem Release steckt.

## Lizenz

[MIT](../../LICENSE).

## Danksagungen und Lizenzen Dritter

GitPoulpi baut auf Open-Source-Bibliotheken auf und verwendet Farbwerte aus veröffentlichten Designs. Deren Lizenzen und Danksagungen, einschließlich der Autoren der Designs, stehen in [THIRD-PARTY-LICENSES.txt](../../THIRD-PARTY-LICENSES.txt). Die Datei wird mit jeder Version ausgeliefert; das Fenster „Über GitPoulpi“ und `gitpoulpi licenses` zeigen sie ebenfalls an.

## Marken

GitKraken ist eine Marke des jeweiligen Inhabers. GitPoulpi ist ein unabhängiges Projekt, steht in keiner Verbindung zu diesem und wird von ihm weder unterstützt noch gesponsert; der Name wird nur genannt, um Kompatibilität und Inspiration zu beschreiben.
