<p align="center">
  <img src="assets/logo.svg" width="120" alt="Logo do Koala">
</p>

<h1 align="center">Koala</h1>

<p align="center">
  Um terminal com contentores: os mesmos ficheiros, contas diferentes.
</p>

![Dois separadores, cada um com a sua identidade Git](docs/contentores.png)

## Porquê

Trabalhar com uma conta pessoal e outra da empresa na mesma máquina costuma dar em
`gh auth switch`, commits com o e-mail errado e chaves SSH misturadas. No Koala cada
separador pertence a um contentor, como no Firefox: os seus projectos são os mesmos em
todos, mas as contas não.

```text
[pessoal]  $ gh auth status    → conta pessoal
[trabalho] $ gh auth status    → conta da empresa
```

## O que fica separado

| Por contentor | Partilhado |
|---|---|
| Git (`.gitconfig`), `gh`, SSH, GPG | Os seus ficheiros e projectos |
| npm, AWS, Azure, Google Cloud, kube, Docker | Programas instalados |
| Porta-chaves e histórico da shell | `.bashrc` |

Os dados de cada contentor ficam em `~/.local/share/koala/<nome>`.

## Instalação

Requer **Ubuntu 24.04 ou Zorin 18**, 64 bits.

1. Descarregue o `Koala-x86_64.AppImage` da [última release](https://github.com/bigptlg/koala-terminal/releases/latest).
2. Nas propriedades do ficheiro, active «Executar como programa» e abra-o.
3. Em **Definições**, clique em **Preparar o sistema** (pede a palavra-passe).
4. Se quiser, ligue **Koala como terminal** e termine a sessão.

Em alternativa, há um pacote `.deb` (Ubuntu 24.04 e Zorin 18; gerado com `./gerar-deb.sh`):

```bash
sudo apt install ./koala_0.3.0_amd64.deb
```

Ou pelo terminal:

```bash
gh release download --repo bigptlg/koala-terminal --pattern '*.AppImage'
chmod +x Koala-x86_64.AppImage
./Koala-x86_64.AppImage
```

## Primeira configuração

Uma vez em cada contentor:

```bash
git config --global user.name  "O seu nome"
git config --global user.email "email-desta-conta@exemplo.com"
gh auth login
```

O endereço de login é apenas mostrado no terminal. Abra-o no navegador (ou perfil) da
conta certa: o `Ctrl`+clique usa o navegador predefinido.

Sem o `gh`, use uma chave SSH por contentor:

```bash
ssh-keygen -t ed25519
cat ~/.ssh/id_ed25519.pub    # adicionar em GitHub > Settings > SSH keys
```

## Atalhos

| Atalho | Acção |
|---|---|
| Botão **+** | Separador num contentor, ou criar um novo |
| `Ctrl+T` | Novo separador no mesmo contentor, na mesma pasta |
| `Ctrl+Shift+T` | Reabrir o último separador ou janela fechados (mesmo contentor e pasta) |
| `Ctrl+Shift+1`…`9` | Novo separador no contentor com esse número |
| `Alt+1`…`9` | Ir para o separador com esse número |
| `Ctrl+Shift+E` / `O` | Dividir lado a lado / em cima e baixo (mesmo contentor) |
| `Ctrl+Shift+setas` | Mudar de painel |
| `Ctrl+W` | Fechar painel ou separador (pede confirmação se houver um comando a correr) |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Separador seguinte / anterior (também `Ctrl+PageDown` / `PageUp`) |
| `Ctrl` `+` / `-` / `0` | Ampliar / reduzir / tamanho normal |
| Botão direito | Menu: copiar, colar, abrir noutro contentor, limpar, apagar tudo, abrir ligação… (`Shift` em programas que usam o rato) |
| `Ctrl+N` | Nova janela no mesmo contentor |
| `Ctrl+Shift+C` / `V` / `A` | Copiar / colar / seleccionar tudo |
| `Ctrl+Backspace` | Apagar a palavra anterior |
| `Ctrl`+clique | Abrir um endereço |
| `Ctrl+Shift+F` | Localizar (`Enter` para cima, `Shift+Enter` para baixo, `Esc` fecha) |
| `Ctrl+Shift+M` | Tema seguinte |
| `Ctrl+,` | Definições |

## Aparência

Cinco temas: **escuro**, **claro**, **imagem**, **vidro** e **azul**.

| Definições | Localizar |
|---|---|
| ![Painel de definições](docs/definicoes.png) | ![Barra de localizar](docs/localizar.png) |

- **Imagem** desenha o papel de parede, ou uma imagem sua, desfocado por baixo do terminal.
- **Vidro** desfoca o que está atrás da janela através de uma extensão própria, só para
  GNOME 46. Instala-se nas Definições; termine a sessão depois. Sem ela, fica apenas transparente.

O tipo de letra escolhe-se em **Definições → Texto**.

## Sessão, títulos e avisos

- Os separadores mostram o comando em curso ou a pasta. Um nome escolhido por si mantém-se.
- Ao abrir, o Koala repõe janelas, separadores, painéis e pastas (não os programas que
  estavam a correr). Se um comando demorado terminar sem estar a olhar, recebe um aviso.
- Em `~/.config/koala/config.toml`: `restaurar_sessao = false` e `avisar_segundos = 10`
  (`0` desliga os avisos).

## Saída, leitura e colar

No menu do botão direito: **Guardar a saída…**, **Copiar como HTML** (a seleção, ou tudo) e
**Só de leitura** (🔒 no separador). Colar várias linhas pede confirmação; para desligar,
`avisar_colar = false`.

## Linha de comandos

```bash
koala --tab --title logs --working-directory /var/log
koala --tab -e "tail -f syslog"
koala --version
```

`--tab` junta um separador ao Koala já aberto; sem nenhum, abre uma janela.

## Línguas

Português, inglês, espanhol e francês, conforme o sistema. Para escolher:
`lingua = "en"` no `config.toml`.

## Terminal predefinido

O interruptor **Koala como terminal** muda o `Ctrl+Alt+T` e o terminal predefinido; ao
desligar, repõe o anterior. Cria também o comando `koala` (em `~/.local/bin`) e define
`$TERMINAL`. Também pela linha de comandos:

```bash
koala predefinido ativar
koala predefinido repor
```

Reponha o terminal nativo antes de desinstalar o Koala.

Para a opção «Abrir no Koala» nos Ficheiros:

```bash
sudo apt install python3-nautilus
nautilus -q
```

## sudo

Dentro de um contentor, `sudo` funciona como de costume: na mesma pasta, no mesmo
terminal e com canalizações (`echo linha | sudo tee ficheiro`). Por baixo, o Koala corre o
`sudo` verdadeiro fora do contentor, porque lá dentro nenhum processo pode ganhar privilégios.

- O comando corre **sem o isolamento**: não use `sudo` para `git`, `gh` ou `ssh`, que
  passariam a usar as contas de fora.
- A palavra-passe fica lembrada em cada separador, como num terminal normal (15 minutos
  por omissão). `sudo -k` esquece-a já.
- `Ctrl+Z` não suspende um comando com `sudo`.

## Separar mais pastas

Em `~/.config/koala/config.toml`:

```toml
isolar = [".config/outra-ferramenta"]
```

## Compilar

Precisa do [Rust](https://rustup.rs).

```bash
./instalar.sh          # compila e instala a partir do código
./gerar-appimage.sh    # gera o Koala-x86_64.AppImage
./integrar-appimage.sh # põe o AppImage no menu e na dock
```

## Limitações

- Separa identidades; **não é uma barreira de segurança** contra programas maliciosos.
- O `sudo` de um contentor corre **fora** dele (ver abaixo); `su` e `pkexec` não funcionam.
- O token do `gh` fica em texto simples dentro da pasta do contentor.
- Ferramentas que guardam contas noutros sítios continuam partilhadas até as juntar a `isolar`.
- Variáveis com tokens escritas no seu `.bashrc` aparecem em todos os contentores.
- Um editor aberto fora do contentor (ex.: VS Code) usa as contas dele. Faça commit e
  push no terminal do contentor.
- Para apagar um contentor, remova o bloco dele no `config.toml` e a sua pasta.

## Criador

Pedro de Oliveira

## Histórico de comandos

Botão direito → **Ver histórico** (ou Ctrl+Shift+H). Cada contentor mostra o seu.
Clicar num comando escreve-o no terminal sem o executar: edite e carregue em Enter.
Enter na caixa de procura escolhe o primeiro resultado. Funciona com bash.

## Separadores e janelas

- Duplo clique no separador (ou Ctrl+Shift+R) muda o nome; vazio repõe o do contentor.
- No menu do botão direito: **Mover para nova janela** ou **para outra janela**. Em Wayland
  também pode arrastar o separador para outra janela, ou para fora; em X11 o arrasto está
  desligado. O que está a correr continua. Só entre janelas abertas pelo mesmo
  Koala (Ctrl+N): um Koala lançado à parte é outro programa.

## Personalizar

- **F11**: ecrã inteiro.
- Arrastar ficheiros para o terminal escreve os caminhos (não executa). Nomes com mudanças
  de linha são ignorados.
- Em **Definições**: cores e paleta, linhas de histórico, forma do cursor e atalhos.
  `Ctrl+Shift+1`…`9` é fixo. Os valores da tabela acima são os de origem.
