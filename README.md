# Koala: terminal com contentores

Os ficheiros são os mesmos em todos os contentores; só as contas mudam. Cada
contentor tem o seu `.gitconfig`, `.npmrc`, histórico e as pastas `.ssh`,
`.gnupg`, `gh`, `aws`, `gcloud`, `kube`, `docker` e porta-chaves, guardados em
`~/.local/share/koala/<nome>`.

## AppImage

1. Nas propriedades do ficheiro, ative «Executar como programa» e abra-o.
2. Em **Definições**, clique em **Preparar o sistema** (pede a palavra-passe).
3. Ainda em Definições, ligue **Koala como terminal** e termine a sessão.

Não é preciso correr comandos. Requer Ubuntu 24.04 / Zorin 18, 64 bits.

Para gerar de novo: `./gerar-appimage.sh`. Requer Ubuntu 24.04 / Zorin 18 ou mais recente.

Para o ter no menu e na dock com o seu logo (`assets/logo.svg`):

    ./integrar-appimage.sh

## Instalar a partir do código

    ./instalar.sh

## Usar

- Botão **+**: abrir um separador num contentor, ou criar um novo
- `Ctrl+Shift+T`: novo separador no mesmo contentor
- `Ctrl+W`: fechar separador
- `Ctrl+Shift+C` / `Ctrl+Shift+V`: copiar / colar
- `Ctrl+Shift+A`: selecionar tudo
- `Ctrl`+clique num endereço: abrir no navegador predefinido
- Botão da lupa ou `Ctrl+Shift+F`: barra de localizar no histórico (`Enter` para cima,
  `Shift+Enter` para baixo, `Esc` fecha)
- `Ctrl+Backspace`: apagar a palavra anterior
- `Ctrl+N`: nova janela no mesmo contentor
- Botão **Tema** ou `Ctrl+Shift+M`: escuro, claro, imagem, vidro ou azul. No `config.toml`,
  `opacidade` (0.2 a 1.0) regula a transparência dos temas imagem e vidro
- Botão **Definições** ou `Ctrl+,`: painel lateral com temas, opacidade, desfoque,
  imagem de fundo e terminal predefinido

## Terminal predefinido

Ativar cria também o comando `koala` (em `~/.local/bin`) e define `$TERMINAL`,
usado por gestores de ficheiros como o RustyFiles. Termine a sessão e volte a
entrar para ter efeito.

Em **Definições**, o interruptor **Koala como terminal** muda o `Ctrl+Alt+T`
e o terminal predefinido; ao desligar, repõe o anterior. Também pela linha de
comandos: `koala predefinido ativar` ou `koala predefinido repor`.

Antes de desinstalar o Koala, reponha o terminal nativo.

### «Abrir no Koala» nos Ficheiros

    sudo apt install python3-nautilus
    nautilus -q

A opção aparece depois de ativar o Koala como terminal, ao lado do «Abrir no
terminal» de origem, que continua a abrir o terminal nativo.

## Tema Imagem

Não precisa de extensões: desenha o papel de parede (ou a imagem que escolher)
desfocado por baixo do terminal. Não mostra as janelas que estão por trás.

## Desfoque (tema Vidro)

O desfoque real é feito por uma extensão própria, só para GNOME 46:

    ./instalar-vidro.sh          # depois termine a sessão e volte a entrar
    ./instalar-vidro.sh ativar

Sem a extensão, o tema Vidro fica apenas transparente.

## Primeira configuração (uma vez em cada contentor)

    git config --global user.name  "O seu nome"
    git config --global user.email "email-desta-conta@exemplo.com"
    gh auth login

O endereço de login é apenas mostrado no terminal. Abra-o no contentor do Brave
da mesma conta. Sem o gh, use uma chave SSH por contentor:

    ssh-keygen -t ed25519
    cat ~/.ssh/id_ed25519.pub    # adicionar em GitHub > Settings > SSH keys

## Separar mais pastas

Em `~/.config/koala/config.toml`, a lista `isolar` aceita outras pastas, por
exemplo `isolar = [".config/outra-ferramenta"]`.

## Limitações

- `sudo` não funciona dentro de um contentor. Use um separador «sem contentor».
- Isto separa identidades; não é uma barreira de segurança contra programas maliciosos.
- Sem o porta-chaves do sistema, o token do `gh` fica em texto simples dentro da
  pasta do contentor.
- Ferramentas que guardam contas noutros sítios continuam partilhadas até
  as juntar à lista `isolar`.
- Variáveis com tokens escritas no seu `.bashrc` aparecem em todos os contentores.
- Um editor já aberto fora do contentor (ex.: VS Code) usa as contas dele. Faça
  commit e push no terminal do contentor.
- Para apagar um contentor, remova o bloco dele no `config.toml` e a sua pasta.

## Criador

Pedro de Oliveira
