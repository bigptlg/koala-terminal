mod config;
mod confirmar;
mod menu;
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
        _ => println!("{AJUDA}"),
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
    // É assim que outros programas pedem ao terminal para executar algo.
    let comando = match args.split_first() {
        Some((opcao, resto)) if ["-e", "-x", "--"].contains(&opcao.as_str()) && !resto.is_empty() => {
            // Um único texto com espaços é uma linha de comandos.
            Some(match resto {
                [linha] if linha.contains(' ') => vec!["sh".into(), "-c".into(), linha.clone()],
                _ => resto.to_vec(),
            })
        }
        _ => None,
    };
    let resultado = if args.is_empty() || comando.is_some() {
        // Dentro de um contentor não se mexe nas definições do utilizador.
        if std::env::var_os("CAIXA").is_none() {
            if let Err(e) = predefinido::atualizar() {
                eprintln!("koala: não foi possível atualizar a integração: {e}");
            }
        }
        Config::carregar().map(|config| ui::correr(config, comando))
    } else {
        cli(&args).map(|_| gtk::glib::ExitCode::SUCCESS)
    };
    resultado.unwrap_or_else(|e| {
        eprintln!("koala: {e}");
        gtk::glib::ExitCode::FAILURE
    })
}
