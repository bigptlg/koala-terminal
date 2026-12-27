# Criado pelo Koala: acrescenta «Abrir no Koala» ao menu dos Ficheiros.
import subprocess

from gi.repository import GObject, Nautilus

PROGRAMA = @PROGRAMA@


class Koala(GObject.GObject, Nautilus.MenuProvider):
    def _item(self, nome, pasta):
        caminho = pasta.get_location().get_path()
        if not pasta.is_directory() or not caminho:
            return []
        item = Nautilus.MenuItem(name=nome, label="Abrir no Koala")
        item.connect("activate", lambda _: subprocess.Popen(
            [PROGRAMA], cwd=caminho, start_new_session=True))
        return [item]

    def get_file_items(self, *args):
        ficheiros = args[-1]
        if len(ficheiros) != 1:
            return []
        return self._item("Koala::pasta", ficheiros[0])

    def get_background_items(self, *args):
        return self._item("Koala::fundo", args[-1])
