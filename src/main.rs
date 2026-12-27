mod arrastar;
mod atalhos;
mod config;
mod confirmar;
mod menu;
mod opcoes;
mod lingua;
mod paineis;
mod pedido;
mod sessao;
mod contentor;
mod fechados;
mod definicoes;
mod fundo;
mod historico;
mod ligacoes;
mod localizar;
mod processo;
mod ponte;
mod predefinido;
mod sistema;
mod tema;
mod ui;
mod vidro;

use config::Config;
use std::{io, os::unix::process::CommandExt, process::Command};

const AJUDA: &str = "\
koala                               abre o terminal
koala lista                         mostra os contentores
koala novo <nome> [#cor]            cria um contentor
koala entrar <nome> [-- comando]    usa um contentor no terminal atual
koala -e <comando>                  abre uma janela a executar o comando
koala --tab                         separador novo no Koala aberto
koala --working-directory <pasta>   começa nessa pasta
koala --title <nome>                dá nome ao separador
koala --version                     mostra a versão
koala predefinido ativar|repor      muda o terminal predefinido do sistema";

fn cli(args: &[String]) -> io::Result<()> {
    let mut config = Config::carregar()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["predefinido", "ativar"] => predefinido::ativar()?,
        ["predefinido", "repor"] => predefinido::repor()?,
        ["lista"] => {
            for c in &config.contentores {
                println!("{:<16} {}  {}", c.nome, c.cor, contentor::pasta(&c.nome).display());
            }
        }
        ["novo", nome] => config.adicionar(nome, "#51cd00")?,
        ["novo", nome, cor] => config.adicionar(nome, cor)?,
        ["entrar", nome, resto @ ..] => {
            let c = config
                .procurar(nome)
                .ok_or_else(|| io::Error::other(format!("o contentor '{nome}' não existe")))?;
            let resto = resto.strip_prefix(&["--"]).unwrap_or(resto);
            let comando: Vec<String> = if resto.is_empty() {
                vec![contentor::shell()]
            } else {
                resto.iter().map(|s| s.to_string()).collect()
            };
            let argv = contentor::argumentos(&config, c, &comando)?;
            // exec só regressa se falhar
            return Err(Command::new(&argv[0]).args(&argv[1..]).exec());
        }
        _ => println!("{}", lingua::t(AJUDA)),
    }
    Ok(())
}

/// A aplicação chamava-se Caixas: traz os contentores e as definições antigas.
fn migrar() -> io::Result<()> {
    if std::env::var_os("CAIXA").is_some() {
        return Ok(()); // dentro de um contentor não se mexe nas pastas
    }
    for base in [".config", ".local/share"] {
        let antiga = config::home().join(base).join("caixas");
        let nova = config::home().join(base).join("koala");
        if antiga.is_dir() && !nova.exists() {
            std::fs::rename(&antiga, &nova)?;
        }
    }
    Ok(())
}

fn main() -> gtk::glib::ExitCode {
    // Sem isto apareceriam contentores vazios no lugar dos seus.
    if let Err(e) = migrar() {
        eprintln!("koala: não foi possível mover os dados do Caixas: {e}");
        return gtk::glib::ExitCode::FAILURE;
    }
    // O AppImage deixa variáveis que passariam para os terminais e baralham
    // outros programas (ex.: gerar AppImages).
    std::env::remove_var("OWD");
    std::env::remove_var("ARGV0");
    let args: Vec<String> = std::env::args().skip(1).collect();
    lingua::iniciar(&Config::carregar().map(|c| c.lingua).unwrap_or_default());
    if args.iter().any(|a| a == "--version") && args.len() == 1 {
        println!("koala {}", env!("CARGO_PKG_VERSION"));
        return gtk::glib::ExitCode::SUCCESS;
    }
    let resultado = if let Some(mut p) = pedido::ler(&args) {
        // Uma pasta relativa é relativa a quem chamou, não ao Koala que a recebe.
        if let Some(pasta) = p.pasta.take() {
            match std::fs::canonicalize(&pasta).ok().filter(|p| p.is_dir()) {
                Some(absoluta) => p.pasta = Some(absoluta),
                None => {
                    eprintln!("koala: {}: {}", lingua::t("a pasta não existe"), pasta.display());
                    return gtk::glib::ExitCode::FAILURE;
                }
            }
        }
        // Sem pasta pedida, é a de onde se chamou.
        if p.separador {
            p.pasta = p.pasta.or_else(|| std::env::current_dir().ok());
            if pedido::entregar(&p) {
                return gtk::glib::ExitCode::SUCCESS;
            }
        }
        // Dentro de um contentor não se mexe nas definições do utilizador.
        if std::env::var_os("CAIXA").is_none() {
            if let Err(e) = predefinido::atualizar() {
                eprintln!("koala: {e}");
            }
        }
        Config::carregar().map(|config| ui::correr(config, p))
    } else {
        cli(&args).map(|_| gtk::glib::ExitCode::SUCCESS)
    };
    resultado.unwrap_or_else(|e| {
        eprintln!("koala: {e}");
        gtk::glib::ExitCode::FAILURE
    })
}
