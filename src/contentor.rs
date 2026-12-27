//! Como no Firefox: os ficheiros são os mesmos em todos os contentores, só as
//! contas mudam. O bubblewrap monta as pastas de credenciais de cada contentor
//! por cima das verdadeiras (~/.ssh, ~/.config/gh, etc.).

use crate::config::{home, Config, Contentor};
use crate::ponte;
use std::{env, fs, io, os::unix::fs::DirBuilderExt, path::Path, path::PathBuf, process::Command};

/// Pastas com contas ou chaves: cada contentor tem as suas.
const ISOLAR: &[&str] = &[
    ".ssh", ".gnupg", ".config/gh", ".config/git", ".aws", ".azure", ".config/gcloud",
    ".kube", ".docker", ".local/share/keyrings",
];

/// Ficheiros do anfitrião com tokens, escondidos dentro dos contentores.
const ESCONDER: &[&str] = &[
    ".git-credentials", ".netrc", ".npmrc", ".pypirc", ".cargo/credentials.toml",
    ".nimble/github_api_token",
];

/// Variáveis que levariam credenciais ou configuração do anfitrião para dentro.
const LIMPAR: &[&str] = &[
    "SSH_AUTH_SOCK", "SSH_AGENT_PID", "GPG_AGENT_INFO", "DBUS_SESSION_BUS_ADDRESS",
    "GH_TOKEN", "GITHUB_TOKEN", "GH_CONFIG_DIR", "GIT_SSH_COMMAND",
    "GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL",
    "NPM_TOKEN", "NODE_AUTH_TOKEN", "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
];

pub fn shell() -> String {
    env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into())
}

pub fn pasta(nome: &str) -> PathBuf {
    home().join(".local/share/koala").join(nome)
}

fn criar_privada(caminho: &Path) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(caminho)
}

/// Grava cada comando no ficheiro assim que termina, para o «Ver histórico».
/// Fica no fim do PROMPT_COMMAND para não estragar o `$?` de quem já lá está.
const GRAVAR: &str = "PROMPT_COMMAND=\"${PROMPT_COMMAND:+$PROMPT_COMMAND$'\\n'}history -a\"\n";

/// Troca o ficheiro de uma só vez: vários painéis arrancam juntos e nenhum
/// pode ler o ficheiro de arranque a meio de ser escrito.
fn escrever_inteiro(caminho: &Path, texto: &str) -> io::Result<()> {
    let temporario = caminho.with_extension("novo");
    fs::write(&temporario, texto)?;
    fs::rename(&temporario, caminho)
}

/// Sem contentor, o bash só precisa de gravar o histórico à medida.
pub fn argumentos_anfitriao(mut comando: Vec<String>) -> Vec<String> {
    let bash = comando.len() == 1 && comando[0] == shell() && comando[0].ends_with("bash");
    let rc = pasta(".rc-anfitriao");
    let texto = format!("[ -f ~/.bashrc ] && . ~/.bashrc\n{GRAVAR}");
    if bash && criar_privada(&pasta("")).is_ok() && escrever_inteiro(&rc, &texto).is_ok() {
        comando.extend(["--rcfile".into(), rc.to_string_lossy().into_owned()]);
    }
    comando
}

/// O bash lê o seu ~/.bashrc normal e depois este ajuste do contentor.
fn escrever_rc(privada: &Path, c: &Contentor) -> io::Result<PathBuf> {
    let (r, g, b) = rgb(&c.cor);
    let historico = privada.join(".bash_history");
    let rc = privada.join(".rc");
    // Depois do ~/.bashrc, que pode ter mexido no PATH.
    let ponte = ponte::pasta().map(|p| format!("PATH='{}':$PATH\n", p.display())).unwrap_or_default();
    escrever_inteiro(
        &rc,
        &format!(
            "[ -f ~/.bashrc ] && . ~/.bashrc\n\
             HISTFILE='{}'\n\
             PS1='\\[\\e[1;38;2;{r};{g};{b}m\\][{}]\\[\\e[0m\\] '\"$PS1\"\n\
             {GRAVAR}\
             {ponte}",
            historico.display(),
            c.nome
        ),
    )?;
    Ok(rc)
}

fn verificar_bwrap() -> io::Result<()> {
    let ok = Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "true"])
        .output()
        .is_ok_and(|s| s.status.success());
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(
            crate::lingua::t("o bubblewrap não está instalado ou está bloqueado. Abra Definições e clique em «Preparar o sistema»"),
        ))
    }
}

/// "#rrggbb" -> (r, g, b). Uma cor mal escrita vira cinzento.
pub fn rgb(cor: &str) -> (u8, u8, u8) {
    let hex = cor.trim_start_matches('#');
    let parte = |i: usize| hex.get(i..i + 2).and_then(|p| u8::from_str_radix(p, 16).ok());
    match (parte(0), parte(2), parte(4)) {
        (Some(r), Some(g), Some(b)) => (r, g, b),
        _ => (128, 128, 128),
    }
}

/// Linha de comandos do bwrap que corre `comando` dentro do contentor.
pub fn argumentos(config: &Config, c: &Contentor, comando: &[String]) -> io::Result<Vec<String>> {
    if env::var_os("CAIXA").is_some() {
        return Err(io::Error::other(crate::lingua::t("já está dentro de um contentor")));
    }
    verificar_bwrap()?;
    let home = home();
    let raiz = pasta("");
    let privada = pasta(&c.nome);
    criar_privada(&privada)?;
    let texto = |p: &Path| p.to_string_lossy().into_owned();

    let mut a: Vec<String> = Vec::new();
    let mut juntar = |partes: &[&str]| a.extend(partes.iter().map(|s| s.to_string()));

    juntar(&["bwrap", "--die-with-parent", "--dev-bind", "/", "/"]);
    // Um contentor não vê os dados dos outros.
    juntar(&["--tmpfs", &texto(&raiz), "--bind", &texto(&privada), &texto(&privada)]);

    let extra = config.isolar.iter().map(String::as_str);
    for relativo in ISOLAR.iter().copied().chain(extra) {
        let real = home.join(relativo);
        let propria = privada.join(relativo);
        criar_privada(&real)?; // o ponto de montagem tem de existir
        criar_privada(&propria)?;
        juntar(&["--bind", &texto(&propria), &texto(&real)]);
    }
    for relativo in ESCONDER {
        let real = home.join(relativo);
        if real.is_file() {
            juntar(&["--ro-bind", "/dev/null", &texto(&real)]);
        }
    }
    // O git e o npm substituem estes ficheiros ao gravar, por isso não dá para
    // montar por cima: apontamos para a cópia do contentor.
    juntar(&["--setenv", "GIT_CONFIG_GLOBAL", &texto(&privada.join(".gitconfig"))]);
    juntar(&["--setenv", "NPM_CONFIG_USERCONFIG", &texto(&privada.join(".npmrc"))]);

    // Esconde o porta-chaves, o D-Bus da sessão e os agentes SSH/GPG.
    // Sem isto o gh guardaria os dois tokens no mesmo porta-chaves.
    if let Some(run) = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
        if run.join("bus").exists() {
            juntar(&["--ro-bind", "/dev/null", &texto(&run.join("bus"))]);
        }
        for segredo in ["keyring", "gcr", "gnupg"] {
            if run.join(segredo).is_dir() {
                juntar(&["--tmpfs", &texto(&run.join(segredo))]);
            }
        }
    }

    for var in LIMPAR {
        juntar(&["--unsetenv", var]);
    }
    juntar(&["--setenv", "CAIXA", &c.nome]);
    // Um `sudo` que pede ao Koala para o correr fora do contentor.
    if let Some(bin) = ponte::pasta() {
        let caminho = env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into());
        juntar(&["--setenv", "PATH", &format!("{}:{caminho}", bin.display())]);
    }
    // Os links de login são só mostrados: abra-os no contentor certo do browser.
    juntar(&["--setenv", "BROWSER", "echo"]);
    juntar(&["--setenv", "GH_BROWSER", "echo"]);

    juntar(&["--"]);
    let bash = comando.len() == 1 && comando[0] == shell() && comando[0].ends_with("bash");
    a.extend_from_slice(comando);
    if bash {
        a.push("--rcfile".into());
        a.push(texto(&escrever_rc(&privada, c)?));
    }
    Ok(a)
}
