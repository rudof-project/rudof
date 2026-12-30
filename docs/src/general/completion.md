# Completion Scripts

## Overview

A completion script tells your shell the commands, the options and the values of rudof. After you install it, you can:

- Complete commands: type `rudof val<TAB>` to get `rudof validate`.
- Complete options: type `rudof validate --sch<TAB>` to see the options that start with `--sch`.
- Complete file names and the fixed values of an option.
- See the possible options: press `TAB` twice.

## Supported Shells

| Shell | Name of the shell for `rudof-completions` | File in the release |
| --- | --- | --- |
| Bash | `bash` | `rudof.bash` |
| Zsh | `zsh` | `_rudof` |
| Fish | `fish` | `rudof.fish` |
| PowerShell | `powershell` | `_rudof.ps1` |
| Elvish | `elvish` | `rudof.elv` |
| Nushell | `nushell` | `rudof.nu` |

## Getting the scripts

### From a release (recommended)

Each [GitHub release](https://github.com/rudof-project/rudof/releases) has the file `rudof_X.Y.Z_completions.zip`, with the script of each shell. `X.Y.Z` is the release version. Download the file of the release that you installed. Then follow the [installation instructions](#installation-instructions).

### Via the Nix module

If you use the `programs.rudof` NixOS or home-manager module (see the [Nix module options reference](../references/nix-options.md)), it installs the completions with the package. Nothing more is necessary.

### Generating them yourself

The program `rudof-completions` writes the script of a shell to the terminal. It is a separate program, not a `rudof` subcommand. `cargo install rudof_cli` installs both programs. For example, this command writes the script for Bash:

```sh
rudof-completions bash > rudof.bash
```

From a copy of the repository, use Cargo:

```sh
cargo run --release --bin rudof-completions -- bash > rudof.bash
```

## Installation Instructions

Put the script where your shell looks for completion scripts. Then open a new terminal.

For Bash, with the package `bash-completion`:

```sh
mkdir -p ~/.local/share/bash-completion/completions
cp rudof.bash ~/.local/share/bash-completion/completions/rudof
```

For Fish:

```sh
mkdir -p ~/.config/fish/completions
cp rudof.fish ~/.config/fish/completions/
```

For Zsh, copy the script to a folder of your `fpath`:

```sh
mkdir -p ~/.zfunc
cp _rudof ~/.zfunc/
```

Then add these lines to `~/.zshrc`:

```sh
fpath+=~/.zfunc
autoload -Uz compinit && compinit
```

> [!NOTE]
> The official documentation of each completion system has more information:
> - [Bash Programmable Completion](https://www.gnu.org/software/bash/manual/html_node/Programmable-Completion.html)
> - [Zsh Completion System](https://zsh.sourceforge.io/Doc/Release/Completion-System.html)
> - [Fish Shell Completions](https://fishshell.com/docs/current/completions.html)
> - [PowerShell Tab Completion](https://learn.microsoft.com/en-us/powershell/scripting/learn/shell/tab-completion)
