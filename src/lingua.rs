//! Tradução: o texto em português é a chave; sem tradução, fica em português.

use std::{env, sync::atomic::AtomicUsize, sync::atomic::Ordering::Relaxed};

// 0: português; 1: inglês; 2: espanhol; 3: francês.
static ATUAL: AtomicUsize = AtomicUsize::new(0);

/// Sem língua no sistema fica o português; uma que não temos, o inglês.
fn escolher(codigo: &str) -> usize {
    let codigo = codigo.to_lowercase();
    match codigo.get(..2) {
        None => 0,
        Some("pt") => 0,
        Some("es") => 2,
        Some("fr") => 3,
        _ if codigo.starts_with("c.") || codigo == "posix" => 0,
        _ => 1,
    }
}

pub fn iniciar(definida: &str) {
    let sistema = || {
        ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|v| env::var(v).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default()
    };
    let codigo = if definida.is_empty() { sistema() } else { definida.to_string() };
    ATUAL.store(escolher(&codigo), Relaxed);
}

pub fn t<'a>(pt: &'a str) -> &'a str {
    let lingua = ATUAL.load(Relaxed);
    if lingua == 0 {
        return pt;
    }
    TABELA.iter().find(|l| l.0 == pt).map_or(pt, |l| [l.0, l.1, l.2, l.3][lingua])
}

const TABELA: &[(&str, &str, &str, &str)] = &[
    ("Novo separador", "New tab", "Nueva pestaña", "Nouvel onglet"),
    ("Nova janela", "New window", "Nueva ventana", "Nouvelle fenêtre"),
    ("Reabrir o fechado", "Reopen closed", "Reabrir lo cerrado", "Rouvrir le dernier fermé"),
    ("Fechar separador", "Close tab", "Cerrar pestaña", "Fermer l’onglet"),
    ("Renomear separador", "Rename tab", "Renombrar pestaña", "Renommer l’onglet"),
    ("Separador seguinte", "Next tab", "Pestaña siguiente", "Onglet suivant"),
    ("Separador anterior", "Previous tab", "Pestaña anterior", "Onglet précédent"),
    ("Copiar", "Copy", "Copiar", "Copier"),
    ("Colar", "Paste", "Pegar", "Coller"),
    ("Selecionar tudo", "Select all", "Seleccionar todo", "Tout sélectionner"),
    ("Apagar palavra", "Delete word", "Borrar palabra", "Effacer le mot"),
    ("Localizar", "Find", "Buscar", "Rechercher"),
    ("Ver histórico", "Show history", "Ver historial", "Voir l’historique"),
    ("Dividir lado a lado", "Split side by side", "Dividir en paralelo", "Diviser côte à côte"),
    ("Dividir em cima e baixo", "Split top and bottom", "Dividir arriba y abajo", "Diviser haut et bas"),
    ("Painel à esquerda", "Pane to the left", "Panel de la izquierda", "Volet de gauche"),
    ("Painel à direita", "Pane to the right", "Panel de la derecha", "Volet de droite"),
    ("Painel de cima", "Pane above", "Panel de arriba", "Volet du haut"),
    ("Painel de baixo", "Pane below", "Panel de abajo", "Volet du bas"),
    ("Ampliar", "Zoom in", "Ampliar", "Agrandir"),
    ("Reduzir", "Zoom out", "Reducir", "Réduire"),
    ("Tamanho normal", "Normal size", "Tamaño normal", "Taille normale"),
    ("Ecrã inteiro", "Full screen", "Pantalla completa", "Plein écran"),
    ("Tema seguinte", "Next theme", "Tema siguiente", "Thème suivant"),
    ("Definições", "Settings", "Ajustes", "Préférences"),
    ("Tema", "Theme", "Tema", "Thème"),
    ("Mudar de tema", "Change theme", "Cambiar de tema", "Changer de thème"),
    ("Escuro", "Dark", "Oscuro", "Sombre"),
    ("Claro", "Light", "Claro", "Clair"),
    ("Imagem", "Image", "Imagen", "Image"),
    ("Vidro", "Glass", "Cristal", "Verre"),
    ("Azul", "Blue", "Azul", "Bleu"),
    ("Turquesa", "Turquoise", "Turquesa", "Turquoise"),
    ("Verde", "Green", "Verde", "Vert"),
    ("Amarelo", "Yellow", "Amarillo", "Jaune"),
    ("Laranja", "Orange", "Naranja", "Orange"),
    ("Vermelho", "Red", "Rojo", "Rouge"),
    ("Rosa", "Pink", "Rosa", "Rose"),
    ("Roxo", "Purple", "Morado", "Violet"),
    ("Abrir", "Open", "Abrir", "Ouvrir"),
    ("Copiar endereço", "Copy address", "Copiar dirección", "Copier l’adresse"),
    ("Tudo", "All", "Todo", "Tout"),
    ("Reabrir separador", "Reopen tab", "Reabrir pestaña", "Rouvrir l’onglet"),
    ("Reabrir janela", "Reopen window", "Reabrir ventana", "Rouvrir la fenêtre"),
    ("Mover para nova janela", "Move to new window", "Mover a ventana nueva", "Déplacer vers une nouvelle fenêtre"),
    ("Mover para outra janela", "Move to another window", "Mover a otra ventana", "Déplacer vers une autre fenêtre"),
    ("Abrir no contentor", "Open in container", "Abrir en el contenedor", "Ouvrir dans le conteneur"),
    ("Limpar o ecrã", "Clear screen", "Limpiar pantalla", "Effacer l’écran"),
    ("Apagar tudo", "Clear everything", "Borrar todo", "Tout effacer"),
    ("Limpa o ecrã e o histórico deste separador", "Clears this tab’s screen and scrollback", "Limpia la pantalla y el historial de esta pestaña", "Efface l’écran et l’historique de cet onglet"),
    ("Fechar painel ou separador", "Close pane or tab", "Cerrar panel o pestaña", "Fermer le volet ou l’onglet"),
    ("+ Novo…", "+ New…", "+ Nuevo…", "+ Nouveau…"),
    ("Guardar a saída…", "Save output…", "Guardar la salida…", "Enregistrer la sortie…"),
    ("Guardar a saída", "Save output", "Guardar la salida", "Enregistrer la sortie"),
    ("Não foi possível guardar", "Could not save", "No se pudo guardar", "Impossible d’enregistrer"),
    ("Copiar como HTML", "Copy as HTML", "Copiar como HTML", "Copier en HTML"),
    ("Só de leitura", "Read only", "Solo lectura", "Lecture seule"),
    ("Permitir escrever", "Allow typing", "Permitir escribir", "Autoriser la saisie"),
    ("Colar várias linhas?", "Paste several lines?", "¿Pegar varias líneas?", "Coller plusieurs lignes ?"),
    ("Os comandos podem ser executados assim que forem colados.", "Commands may run as soon as they are pasted.", "Los comandos pueden ejecutarse al pegarlos.", "Les commandes peuvent s’exécuter dès le collage."),
    ("Isto ainda está a correr e vai ser interrompido:", "This is still running and will be stopped:", "Esto sigue en ejecución y se interrumpirá:", "Ceci est encore en cours et sera interrompu :"),
    ("Cancelar", "Cancel", "Cancelar", "Annuler"),
    ("Fechar", "Close", "Cerrar", "Fermer"),
    ("Fechar a janela?", "Close the window?", "¿Cerrar la ventana?", "Fermer la fenêtre ?"),
    ("Fechar o painel?", "Close the pane?", "¿Cerrar el panel?", "Fermer le volet ?"),
    ("Fechar o separador?", "Close the tab?", "¿Cerrar la pestaña?", "Fermer l’onglet ?"),
    ("sem contentor", "no container", "sin contenedor", "sans conteneur"),
    ("Novo contentor…", "New container…", "Nuevo contenedor…", "Nouveau conteneur…"),
    ("Novo contentor", "New container", "Nuevo contenedor", "Nouveau conteneur"),
    ("Criar e abrir", "Create and open", "Crear y abrir", "Créer et ouvrir"),
    ("nome, ex.: cliente-x", "name, e.g. client-x", "nombre, p. ej. cliente-x", "nom, ex. : client-x"),
    ("nome e Enter (vazio repõe)", "name, then Enter (empty resets)", "nombre y Enter (vacío restablece)", "nom puis Entrée (vide réinitialise)"),
    ("terminou", "finished", "ha terminado", "est terminé"),
    ("Demorou", "Took", "Tardó", "Durée :"),
    ("Há um programa a correr neste separador.", "A program is running in this tab.", "Hay un programa en ejecución en esta pestaña.", "Un programme est en cours dans cet onglet."),
    ("Ainda não há comandos.", "No commands yet.", "Todavía no hay comandos.", "Aucune commande pour l’instant."),
    ("Sem resultados.", "No results.", "Sin resultados.", "Aucun résultat."),
    ("Procurar comando", "Search commands", "Buscar comando", "Chercher une commande"),
    ("Fechar (Esc)", "Close (Esc)", "Cerrar (Esc)", "Fermer (Échap)"),
    ("Procurar no histórico", "Search scrollback", "Buscar en el historial", "Chercher dans l’historique"),
    ("Ocorrência anterior (Enter)", "Previous match (Enter)", "Coincidencia anterior (Enter)", "Occurrence précédente (Entrée)"),
    ("Ocorrência seguinte (Shift+Enter)", "Next match (Shift+Enter)", "Coincidencia siguiente (Shift+Enter)", "Occurrence suivante (Maj+Entrée)"),
    ("Distinguir maiúsculas", "Match case", "Distinguir mayúsculas", "Respecter la casse"),
    ("Palavra", "Word", "Palabra", "Mot"),
    ("Só palavra completa", "Whole words only", "Solo palabras completas", "Mots entiers uniquement"),
    ("Expressão regular", "Regular expression", "Expresión regular", "Expression régulière"),
    ("↻ Dar a volta", "↻ Wrap around", "↻ Dar la vuelta", "↻ Boucler"),
    ("Ao chegar ao fim do histórico, continuar do outro lado", "At the end of the scrollback, continue from the other side", "Al llegar al final del historial, seguir por el otro lado", "À la fin de l’historique, reprendre de l’autre côté"),
    ("sem resultados", "no results", "sin resultados", "aucun résultat"),
    ("Imagens", "Images", "Imágenes", "Images"),
    ("Imagem de fundo", "Background image", "Imagen de fondo", "Image de fond"),
    ("Opacidade", "Opacity", "Opacidad", "Opacité"),
    ("Desfoque", "Blur", "Desenfoque", "Flou"),
    ("Escolher imagem…", "Choose image…", "Elegir imagen…", "Choisir une image…"),
    ("Papel de parede", "Wallpaper", "Fondo de escritorio", "Fond d’écran"),
    ("Instalar o desfoque", "Install blur", "Instalar el desenfoque", "Installer le flou"),
    ("Instalado. Termine a sessão e volte a entrar.", "Installed. Log out and back in.", "Instalado. Cierre sesión y vuelva a entrar.", "Installé. Fermez la session et reconnectez-vous."),
    ("Não foi possível instalar", "Could not install", "No se pudo instalar", "Installation impossible"),
    ("Desfoque ativo.", "Blur is on.", "Desenfoque activo.", "Flou actif."),
    ("Sem desfoque: falta a extensão.", "No blur: the extension is missing.", "Sin desenfoque: falta la extensión.", "Pas de flou : extension manquante."),
    ("Texto", "Text", "Texto", "Texte"),
    ("Tipo de letra", "Font", "Tipo de letra", "Police"),
    ("Para ampliar e repor, veja Atalhos.", "To zoom and reset, see Shortcuts.", "Para ampliar y restablecer, vea Atajos.", "Pour le zoom, voir Raccourcis."),
    ("Sistema", "System", "Sistema", "Système"),
    ("Koala como terminal", "Koala as terminal", "Koala como terminal", "Koala comme terminal"),
    ("Ctrl+Alt+T e terminal predefinido.", "Ctrl+Alt+T and default terminal.", "Ctrl+Alt+T y terminal predeterminado.", "Ctrl+Alt+T et terminal par défaut."),
    ("O Ctrl+Alt+T abre o Koala. Termine a sessão para os outros programas.", "Ctrl+Alt+T opens Koala. Log out to apply it to other programs.", "Ctrl+Alt+T abre Koala. Cierre sesión para los demás programas.", "Ctrl+Alt+T ouvre Koala. Fermez la session pour les autres programmes."),
    ("Terminal nativo reposto.", "Native terminal restored.", "Terminal nativo restaurado.", "Terminal d’origine rétabli."),
    ("Não foi possível mudar", "Could not change", "No se pudo cambiar", "Modification impossible"),
    ("Para usar os contentores falta preparar o sistema (uma só vez).", "To use containers, the system must be prepared once.", "Para usar contenedores hay que preparar el sistema (una sola vez).", "Pour les conteneurs, préparez le système (une seule fois)."),
    ("Preparar o sistema", "Prepare system", "Preparar el sistema", "Préparer le système"),
    ("A instalar…", "Installing…", "Instalando…", "Installation…"),
    ("Pronto. Abra um novo separador.", "Done. Open a new tab.", "Listo. Abra una pestaña nueva.", "Terminé. Ouvrez un nouvel onglet."),
    ("Não foi possível preparar. Tente novamente.", "Could not prepare. Try again.", "No se pudo preparar. Inténtelo de nuevo.", "Préparation impossible. Réessayez."),
    ("Criado por Pedro de Oliveira", "Created by Pedro de Oliveira", "Creado por Pedro de Oliveira", "Créé par Pedro de Oliveira"),
    ("Cores", "Colors", "Colores", "Couleurs"),
    ("Cores personalizadas", "Custom colors", "Colores personalizados", "Couleurs personnalisées"),
    ("Fundo", "Background", "Fondo", "Fond"),
    ("Cursor", "Cursor", "Cursor", "Curseur"),
    ("Paleta (normais e vivas)", "Palette (normal and bright)", "Paleta (normales y vivos)", "Palette (normales et vives)"),
    ("Cor", "Color", "Color", "Couleur"),
    ("Copiar as cores do tema", "Copy theme colors", "Copiar los colores del tema", "Copier les couleurs du thème"),
    ("Sem limite", "Unlimited", "Sin límite", "Illimité"),
    ("Bloco", "Block", "Bloque", "Bloc"),
    ("Barra", "Bar", "Barra", "Barre"),
    ("Sublinhado", "Underline", "Subrayado", "Souligné"),
    ("Terminal", "Terminal", "Terminal", "Terminal"),
    ("Linhas de histórico", "Scrollback lines", "Líneas de historial", "Lignes d’historique"),
    ("Cursor a piscar", "Blinking cursor", "Cursor parpadeante", "Curseur clignotant"),
    ("Atalhos", "Shortcuts", "Atajos", "Raccourcis"),
    ("Clique e carregue nas teclas. Esc cancela, Backspace remove.", "Click and press the keys. Esc cancels, Backspace removes.", "Haga clic y pulse las teclas. Esc cancela, Retroceso borra.", "Cliquez puis appuyez sur les touches. Échap annule, Retour arrière supprime."),
    ("Carregue…", "Press keys…", "Pulse…", "Appuyez…"),
    ("Repor os atalhos", "Reset shortcuts", "Restablecer atajos", "Réinitialiser les raccourcis"),
    ("Não foi possível iniciar", "Could not start", "No se pudo iniciar", "Impossible de démarrer"),
    ("Abrir no Koala", "Open in Koala", "Abrir en Koala", "Ouvrir dans Koala"),
    ("a pasta não existe", "the folder does not exist", "la carpeta no existe", "le dossier n’existe pas"),
    ("já está dentro de um contentor", "already inside a container", "ya está dentro de un contenedor", "déjà dans un conteneur"),
    ("o bubblewrap não está instalado ou está bloqueado. Abra Definições e clique em «Preparar o sistema»", "bubblewrap is missing or blocked. Open Settings and click “Prepare system”", "bubblewrap no está instalado o está bloqueado. Abra Ajustes y pulse «Preparar el sistema»", "bubblewrap est absent ou bloqué. Ouvrez les Préférences et cliquez sur « Préparer le système »"),
    ("koala                               abre o terminal\nkoala lista                         mostra os contentores\nkoala novo <nome> [#cor]            cria um contentor\nkoala entrar <nome> [-- comando]    usa um contentor no terminal atual\nkoala -e <comando>                  abre uma janela a executar o comando\nkoala --tab                         separador novo no Koala aberto\nkoala --working-directory <pasta>   começa nessa pasta\nkoala --title <nome>                dá nome ao separador\nkoala --version                     mostra a versão\nkoala predefinido ativar|repor      muda o terminal predefinido do sistema", "koala                               opens the terminal\nkoala lista                         lists the containers\nkoala novo <nome> [#cor]            creates a container\nkoala entrar <nome> [-- comando]    uses a container in this terminal\nkoala -e <comando>                  opens a window running the command\nkoala --tab                         new tab in the running Koala\nkoala --working-directory <pasta>   starts in that folder\nkoala --title <nome>                names the tab\nkoala --version                     shows the version\nkoala predefinido ativar|repor      changes the default terminal", "koala                               abre el terminal\nkoala lista                         lista los contenedores\nkoala novo <nome> [#cor]            crea un contenedor\nkoala entrar <nome> [-- comando]    usa un contenedor en este terminal\nkoala -e <comando>                  abre una ventana con el comando\nkoala --tab                         pestaña nueva en el Koala abierto\nkoala --working-directory <pasta>   empieza en esa carpeta\nkoala --title <nome>                da nombre a la pestaña\nkoala --version                     muestra la versión\nkoala predefinido ativar|repor      cambia el terminal predeterminado", "koala                               ouvre le terminal\nkoala lista                         liste les conteneurs\nkoala novo <nome> [#cor]            crée un conteneur\nkoala entrar <nome> [-- comando]    utilise un conteneur dans ce terminal\nkoala -e <comando>                  ouvre une fenêtre avec la commande\nkoala --tab                         nouvel onglet dans Koala\nkoala --working-directory <pasta>   démarre dans ce dossier\nkoala --title <nome>                nomme l’onglet\nkoala --version                     affiche la version\nkoala predefinido ativar|repor      change le terminal par défaut"),
];

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escolhe_a_lingua() {
        for (codigo, n) in [("pt_AO.UTF-8", 0), ("en_US", 1), ("es", 2), ("fr_FR", 3), ("de", 1), ("C.UTF-8", 0), ("", 0)] {
            assert_eq!(escolher(codigo), n, "{codigo}");
        }
    }
}
