# bruce

**B**anner in **R**ust **U**sing a **C**olor **E**nvironment: print a message in a colored box.

For movie and comic fans, it's rather obvious why I picked the name `bruce`, as `banner` is unfortunately another terminal utility that has been around since the mid-70s.

```console
$ bruce -w 40 -a center Release 1.0
╭──────────────────────────────────────╮
│             Release 1.0              │
╰──────────────────────────────────────╯
```

## Installation

### crates.io

```sh
cargo install bruce
```

### Binary releases

See the available binaries on the [releases](https://github.com/tessus/bruce/releases/) page.

### Build from source

```sh
git clone https://github.com/tessus/bruce.git
cd bruce/
cargo install --path .
```

## Usage

```sh
bruce "Deploy finished"                # quoted message
bruce Deploy finished                  # words are joined with spaces
bruce -m "Deploy finished"             # same, as an option
git log -1 --format=%s | bruce         # from standard input
bruce -w 60% -a right -c 208 Warning   # width, alignment and color
bruce -- "-v is not an option here"    # message starting with a hyphen
```

| Option                   | Description                                         |
|--------------------------|-----------------------------------------------------|
| `-m`, `--message <TEXT>` | Message, instead of positional arguments            |
| `-c`, `--color <0-255>`  | Color of border and text (default: 51)              |
| `--border-color <0-255>` | Color of the border                                 |
| `--text-color <0-255>`   | Color of the text                                   |
| `-w`, `--width <N\|N%>`  | Box width in columns or percent of the terminal     |
| `-a`, `--align <ALIGN>`  | `left`, `center`, `right` (or `l`, `c`, `r`)        |
| `-b`, `--border <STYLE>` | Border style, see below                             |
| `-P`, `--position <POS>` | Box `left`, `center`, `right` in the terminal       |
| `-t`, `--title <TEXT>`   | Title in the top border (not with `hidden`, `none`) |
| `-B`, `--before <N>`     | Empty lines before the box                          |
| `-A`, `--after <N>`      | Empty lines after the box                           |
| `-p`, `--preset <NAME>`  | Use a preset from the config file                   |
| `--presets`              | Show the available presets                          |
| `--color-mode <WHEN>`    | `auto`, `always`, `never`                           |
| `--config <FILE>`        | Use this config file instead of the default ones    |
| `--no-config`            | Read no config file                                 |
| `--colors`               | Show the table of the 256 colors                    |
| `--borders`              | Show all border styles                              |
| `--default-config`       | Print a commented example config file               |
| `-h` / `--help`          | Short help / long help with borders and colors      |
| `-V`, `--version`        | Print the version                                   |

### Layout

- Without a width, the box is half as wide as the terminal, at least 50 columns, and never wider than the terminal.
- A width given with `-w` is used as is. The minimum is 6.
- Long lines are wrapped at spaces. Words that don't fit are split.
- Tabs become 4 spaces. ANSI sequences and other control characters are removed from the message.
- Only real newlines break lines. A typed `\n` is printed as is.

### Border styles

| Style     | Short      | Looks like                   |
|-----------|------------|------------------------------|
| `none`    | `o`, `off` | no frame and no padding      |
| `hidden`  | `h`        | a frame of spaces            |
| `normal`  | `n`        | `┌───┐`                      |
| `rounded` | `r`        | `╭───╮` (default)            |
| `thick`   | `t`        | `┏━━━┓`                      |
| `double`  | `d`        | `╔═══╗`                      |
| `ascii`   | `a`        | `+---+`                      |

## Colors

Run `bruce --colors` to see all 256 colors with their numbers.

In `auto` mode, color is used if the output is a terminal and `TERM` is not `dumb`. The first of these that applies decides:

1. `--color-mode`
2. `FORCE_COLOR` (not empty and not `0`): color on
3. `NO_COLOR` (not empty): color off
4. `color_mode` in the config file
5. `auto`

bruce always emits 256-color codes and does not downgrade them for terminals with fewer colors.

## Configuration

Only one file is read: `$XDG_CONFIG_HOME/bruce.toml` (usually `~/.config/bruce.toml`) if it exists, otherwise `/etc/bruce.toml`. The files are not merged. Only [presets](#presets) can also come from `/etc/bruce.toml` if there is a user file.

```toml
color = 51
border_color = 33               # default: color
text_color = 255                # default: color
color_mode = "auto"             # auto, always, never
width = "50%"                   # or columns; capped at the terminal width
min_width = 50                  # only for the default width
align = "left"                  # left, center, right
border = "rounded"              # see "Border styles"
position = "left"               # left, center, right
before = 0                      # empty lines before the box
after = 0                       # empty lines after the box
keep_trailing_newlines = false  # true: each adds an empty line in the box
```

All keys are optional. `bruce --default-config` prints a commented file to start from.

Command line options override the file. `-c` also overrides `border_color` and `text_color`. An invalid value is an error, and an unknown key produces a warning.

### Presets

A preset is a named group of settings, used with `--preset <NAME>`:

```toml
[preset.warning]
title = "Warning"
color = 208
border = "thick"
```

```sh
bruce --preset warning "Disk almost full"
bruce --presets     # list the presets and the files they come from
```

A preset may set any config key, and `title`. Put presets after the general settings of the file.

The first of these that sets a value wins: command line, preset, general settings of the file, built-in default. A `color` also beats `border_color` and `text_color` from a later place in that list. `FORCE_COLOR` and `NO_COLOR` rank above a preset's `color_mode`.

A preset is looked up in the user file first, then in `/etc/bruce.toml`. Presets of the same name are not combined. With `--config`, only that file is used.

## License

[MIT](LICENSE)
