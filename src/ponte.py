# Ponte do sudo do Koala.
#
# Dentro de um contentor o sudo não pode ganhar privilégios. Este ficheiro, com
# o nome «sudo» no PATH do contentor, pede ao Koala que corra o sudo verdadeiro
# fora dele, na mesma pasta e ligado ao mesmo terminal. A palavra-passe continua
# a ser pedida pelo sudo: a ponte não dá permissões que não tivesse já.
import fcntl
import json
import os
import select
import shutil
import signal
import socket
import struct
import subprocess
import sys
import termios
import traceback
import tty

SUDO = "/usr/bin/sudo"


def ler_tudo(ligacao, quantos):
    dados = b""
    while len(dados) < quantos:
        parte = ligacao.recv(quantos - len(dados))
        if not parte:
            raise ConnectionError("ligação interrompida")
        dados += parte
    return dados


def escrever_tudo(fd, dados):
    while dados:
        dados = dados[os.write(fd, dados):]


# ---- dentro do contentor ----------------------------------------------------

def cliente():
    pasta = os.path.dirname(os.path.abspath(__file__))
    ambiente = dict(os.environ)
    # Sem a pasta da ponte: o sudo de fora não se pode voltar a chamar a si.
    ambiente["PATH"] = os.pathsep.join(
        p for p in ambiente.get("PATH", "").split(os.pathsep) if p != pasta
    )
    try:
        terminal = os.open("/dev/tty", os.O_RDWR | os.O_NOCTTY)
    except OSError:
        terminal = None
    pedido = json.dumps({
        "argumentos": sys.argv[1:],
        "pasta": os.getcwd(),
        "ambiente": ambiente,
        "terminal": terminal is not None,
    }).encode()

    ligacao = socket.socket(socket.AF_UNIX)
    try:
        ligacao.connect(os.path.join(os.path.dirname(pasta), "sudo.sock"))
        descritores = [0, 1, 2] + ([] if terminal is None else [terminal])
        socket.send_fds(ligacao, [struct.pack("!I", len(pedido))], descritores)
        ligacao.sendall(pedido)
        codigo = struct.unpack("!i", ler_tudo(ligacao, 4))[0]
    except KeyboardInterrupt:
        codigo = 130
    except OSError:
        print("koala: a ponte do sudo não está disponível. Abra um separador novo.",
              file=sys.stderr)
        codigo = 1
    sys.exit(codigo)


# ---- fora do contentor ------------------------------------------------------

def tamanho(origem, destino):
    """Copia o tamanho da janela de um terminal para o outro, se mudou."""
    novo = fcntl.ioctl(origem, termios.TIOCGWINSZ, bytes(8))
    if novo != fcntl.ioctl(destino, termios.TIOCGWINSZ, bytes(8)):
        fcntl.ioctl(destino, termios.TIOCSWINSZ, novo)


def desistiu(ligacao, espera):
    """O cliente fechou a ligação (separador fechado, processo morto)."""
    return bool(select.select([ligacao], [], [], espera)[0]) and not ligacao.recv(1)


def sem_terminal(ligacao, pedido, fds):
    # Sem onde pedir a palavra-passe: -n falha com uma mensagem clara.
    processo = subprocess.Popen(
        [SUDO, "-n", *pedido["argumentos"]], stdin=fds[0], stdout=fds[1], stderr=fds[2],
        cwd=pedido["pasta"], env=pedido["ambiente"], start_new_session=True)
    while processo.poll() is None:
        if desistiu(ligacao, 0.1):
            os.killpg(processo.pid, signal.SIGTERM)
            break
    return processo.wait()


def com_terminal(ligacao, pedido, fds):
    """Dá ao sudo um terminal próprio e passa tudo entre ele e o do contentor."""
    real = fds[3]
    mestre, escravo = os.openpty()
    tamanho(real, mestre)
    # O que não for terminal (canalizações, ficheiros) segue diretamente.
    saidas = [escravo if os.isatty(fd) else fd for fd in fds[:3]]
    processo = subprocess.Popen(
        [SUDO, *pedido["argumentos"]], stdin=saidas[0], stdout=saidas[1], stderr=saidas[2],
        cwd=pedido["pasta"], env=pedido["ambiente"], start_new_session=True,
        preexec_fn=lambda: fcntl.ioctl(escravo, termios.TIOCSCTTY, 0))
    os.close(escravo)
    antes = termios.tcgetattr(real)
    origens = [mestre, real, ligacao]
    try:
        tty.setraw(real, termios.TCSADRAIN)
        while True:
            acabou = processo.poll() is not None
            prontos = select.select(origens, [], [], 0 if acabou else 0.1)[0]
            if mestre in prontos:
                try:
                    dados = os.read(mestre, 65536)
                except OSError:
                    dados = b""
                if dados:
                    escrever_tudo(real, dados)
                else:
                    origens.remove(mestre)
            elif acabou:
                break
            if acabou:
                continue
            if real in prontos:
                escrever_tudo(mestre, os.read(real, 65536))
            if ligacao in prontos and not ligacao.recv(1):
                break
            tamanho(real, mestre)
    finally:
        os.close(mestre)  # quem ainda estiver a correr recebe SIGHUP
        try:
            termios.tcsetattr(real, termios.TCSADRAIN, antes)
        except termios.error:
            pass  # o separador já foi fechado
    return processo.wait()


def atender(ligacao):
    dono = struct.unpack("3i", ligacao.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))[1]
    if dono != os.getuid():
        return
    cabecalho, fds = socket.recv_fds(ligacao, 4, 4)[:2]
    pedido = json.loads(ler_tudo(ligacao, struct.unpack("!I", cabecalho)[0]))
    executar = com_terminal if pedido["terminal"] and len(fds) == 4 else sem_terminal
    try:
        codigo = executar(ligacao, pedido, list(fds))
    except OSError as erro:
        os.write(fds[2], f"koala: não foi possível correr o sudo: {erro}\r\n".encode())
        codigo = 1
    try:
        ligacao.sendall(struct.pack("!i", codigo if codigo >= 0 else 128 - codigo))
    except BrokenPipeError:
        pass  # já não há quem espere pela resposta


def servir(pasta):
    dono = os.getppid()
    # Sem terminal próprio: se o Koala foi aberto num, o sistema recusaria que
    # a ponte o configurasse por estar em segundo plano.
    os.setsid()
    caminho = os.path.join(pasta, "sudo.sock")
    servidor = socket.socket(socket.AF_UNIX)
    servidor.bind(caminho)
    os.chmod(caminho, 0o600)
    servidor.listen()
    servidor.settimeout(1)
    signal.signal(signal.SIGCHLD, signal.SIG_IGN)  # sem processos zombie
    # Termina com o Koala que o criou.
    while os.getppid() == dono:
        try:
            ligacao = servidor.accept()[0]
        except socket.timeout:
            continue
        if os.fork() == 0:
            signal.signal(signal.SIGCHLD, signal.SIG_DFL)
            servidor.close()
            try:
                ligacao.settimeout(None)
                atender(ligacao)
            except Exception:
                traceback.print_exc()
            finally:
                os._exit(0)
        ligacao.close()
    shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    if os.path.basename(sys.argv[0]) == "sudo":
        cliente()
    else:
        servir(sys.argv[1])
