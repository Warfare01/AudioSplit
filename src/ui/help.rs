//! Page « Aide » : limite des onglets, astuce des deux navigateurs, zone de
//! notification et limites connues.

use eframe::egui;
use egui::{Color32, Frame, Margin, RichText, Stroke, Ui, vec2};

use super::theme;
use super::App;

impl App {
    pub(crate) fn help_page(&mut self, ui: &mut Ui) {
        help_card(ui, None, "Pourquoi les onglets d'un navigateur ne peuvent pas être séparés", |ui| {
            help_paragraph(
                ui,
                "Windows voit tous les onglets d'un même navigateur (Chrome, Edge, Firefox…) comme une seule et même application. Tous les onglets utilisent donc la même sortie et le même micro. AudioSplit ne peut pas changer cette limite de Windows.",
            );
        });
        ui.add_space(12.0);

        help_card(
            ui,
            Some(theme::accent_light()),
            "L'astuce des deux navigateurs",
            |ui| {
                help_paragraph(
                    ui,
                    "Chaque navigateur est une application distincte pour Windows. Utilisez-en deux : chacun reçoit sa propre sortie et son propre micro.",
                );
                ui.add_space(8.0);
                help_step(ui, 1, "Ouvrez deux navigateurs différents : par exemple Chrome pour YouTube et Edge (ou Firefox) pour Netflix.");
                help_step(ui, 2, "Lancez une lecture dans chacun pour qu'ils apparaissent dans le tableau de bord.");
                help_step(ui, 3, "Envoyez Chrome vers vos écouteurs et Edge (ou Firefox) vers votre casque.");
                help_step(ui, 4, "Enregistrez un profil « Jeu + navigateur » : vous retrouverez ce réglage en un clic.");
                ui.add_space(8.0);
                help_paragraph(
                    ui,
                    "La même astuce fonctionne pour le micro : deux navigateurs peuvent utiliser deux micros différents.",
                );
            },
        );
        ui.add_space(12.0);

        help_card(ui, None, "Comment AudioSplit agit sur le son", |ui| {
            help_paragraph(
                ui,
                "AudioSplit utilise la fonction de routage par application de Windows 11, la même que le mélangeur de volume. Le choix s'applique immédiatement. Quand AudioSplit est fermé complètement (menu « Quitter AudioSplit » ou fermeture sans zone de notification), les applications reviennent au son par défaut de Windows et les appareils par défaut qu'AudioSplit avait changés sont rétablis : aucun routage ne reste appliqué. Un profil actif est réappliqué au lancement suivant.",
            );
            ui.add_space(6.0);
            help_paragraph(
                ui,
                "La plupart des applications basculent immédiatement. Certaines gardent leur flux audio ouvert : si le son reste sur l'ancien appareil, mettez la lecture en pause puis relancez-la. Aucun redémarrage de l'application n'est nécessaire.",
            );
            ui.add_space(6.0);
            help_paragraph(
                ui,
                "Le tableau de bord liste toutes les applications ouvertes, pas seulement celle au premier plan : le focus n'a aucune importance. Une application ouverte sans son en cours y figure déjà et peut recevoir sa sortie et son micro : le choix est retenu (mention « Routage en attente ») et s'applique dès qu'elle joue du son ou utilise le micro. Une application sans fenêtre visible (zone de notification) ou une application du Store hébergée par « Cadre d'application Windows » (Calculatrice, Photos…) n'apparaît que lorsqu'elle joue ou enregistre du son.",
            );
            ui.add_space(6.0);
            help_paragraph(
                ui,
                "Le volume de chaque sortie (casque, écouteurs, haut-parleurs) se règle dans la section « Volume des sorties » du tableau de bord, avec un bouton pour couper le son. C'est le volume général de l'appareil dans Windows : il reste actif quand AudioSplit est fermé.",
            );
            ui.add_space(6.0);
            help_paragraph(
                ui,
                "Le volume de chaque application qui joue du son se règle avec son propre curseur (0 à 100 %) et son bouton muet, dans le tableau de bord comme dans le panneau rapide. Une application ouverte qui ne joue pas de son affiche « Volume réglable quand l'application joue du son ». C'est le volume par application de Windows : les autres applications ne changent pas. Le volume des sorties et le volume des applications ne font pas partie des profils.",
            );
            ui.add_space(6.0);
            help_paragraph(
                ui,
                "Aucune donnée ne quitte votre ordinateur et aucun droit administrateur n'est demandé.",
            );
            ui.add_space(6.0);
            help_paragraph(
                ui,
                "AudioSplit est un logiciel libre, publié sous licence GNU GPL v3. Le texte de la licence se trouve dans le fichier LICENSE, à côté de l'application (dossier d'installation ou archive).",
            );
        });
        ui.add_space(12.0);

        help_card(ui, None, "La zone de notification et les profils", |ui| {
            help_paragraph(
                ui,
                "Par défaut, fermer la fenêtre (bouton ×) ne quitte pas AudioSplit : l'application reste dans la zone de notification et continue d'appliquer le profil actif. Un clic gauche sur l'icône rouvre la fenêtre ; un clic droit propose « Ouvrir AudioSplit » et « Quitter ». « Quitter AudioSplit » ferme l'application et remet le routage audio de Windows dans son état d'origine : les applications suivent de nouveau les appareils par défaut et les appareils par défaut changés par AudioSplit sont rétablis. L'onglet Paramètres permet de changer ce comportement. Une seule copie d'AudioSplit peut tourner à la fois : relancer l'application ramène simplement la fenêtre existante au premier plan.",
            );
            ui.add_space(6.0);
            help_paragraph(
                ui,
                "Un profil actif s'applique immédiatement aux applications ouvertes, puis à chaque application listée dès qu'elle démarre. Un réglage modifié à la main désactive le profil actif : le profil reste enregistré, il ne s'applique simplement plus tout seul. Les volumes (sorties et applications) ne font pas partie des profils : chaque appareil et chaque application gardent leur volume Windows. Raccourci : Ctrl+R actualise la liste.",
            );
        });
        ui.add_space(12.0);

        help_card(ui, None, "Les paramètres", |ui| {
            help_paragraph(
                ui,
                "L'onglet Paramètres rassemble les réglages de l'application. La plupart sont enregistrés dans config.toml ; le lancement avec Windows est enregistré dans le registre de l'utilisateur. Les changements s'appliquent immédiatement.",
            );
            ui.add_space(8.0);
            help_bullet(ui, "Thème : Clair, Sombre ou Système (AudioSplit suit alors le mode clair ou sombre de Windows). Le panneau rapide prend le même thème.");
            help_bullet(ui, "Démarrage avec Windows : lance AudioSplit à l'ouverture de votre session, sans droits administrateur. Windows peut désactiver ce lancement dans le Gestionnaire des tâches, onglet « Applications au démarrage ».");
            help_bullet(ui, "Fenêtre et zone de notification : fermer la fenêtre laisse AudioSplit actif dans la zone de notification, ou quitte complètement l'application si l'option est désactivée (les routages appliqués sont alors retirés et les appareils par défaut rétablis).");
            help_bullet(ui, "Raccourci du panneau rapide : afficher le raccourci actuel, le changer ou revenir au raccourci par défaut.");
            help_bullet(ui, "Fichier de réglages : afficher le chemin de config.toml et ouvrir son dossier.");
        });
        ui.add_space(12.0);

        help_card(
            ui,
            Some(theme::accent_light()),
            "Le panneau rapide et son raccourci",
            |ui| {
                help_paragraph(
                    ui,
                    "Le raccourci global Ctrl + Num 9 + Num 8 (maintenir Ctrl, puis appuyer sur 9 et 8 du pavé numérique) affiche ou masque un panneau collé au bord droit de l'écran, par-dessus les autres fenêtres. Il fonctionne aussi quand la fenêtre principale est masquée dans la zone de notification. Les autres applications reçoivent aussi ces touches : le raccourci n'en bloque aucune. Le bouton « Panneau rapide » de la fenêtre principale fait la même chose. Vous n'avez pas de pavé numérique ? Changez le raccourci depuis le bloc « Raccourci du panneau » du menu, à gauche, depuis l'onglet Paramètres, ou depuis le bas du panneau rapide.",
                );
                ui.add_space(6.0);
                help_paragraph(
                    ui,
                    "Le panneau présente, de haut en bas : le volume des sorties, les appareils par défaut de Windows, la sortie, le micro et le volume de chaque application, les profils (enregistrer, appliquer, supprimer) et, tout en bas, le raccourci lui-même.",
                );
                ui.add_space(6.0);
                help_paragraph(
                    ui,
                    "Pour changer le raccourci : bloc « Raccourci du panneau » du menu (à gauche), onglet Paramètres, ou carte en bas du panneau rapide, bouton « Changer ». Maintenez les touches du nouveau raccourci puis relâchez-les, par exemple Ctrl + Alt + P (aucun pavé numérique nécessaire). Échap ou « Annuler » annule. Il faut au moins Ctrl, Alt ou la touche Windows, et 4 touches au maximum. « Par défaut » remet Ctrl + Num 9 + Num 8.",
                );
            },
        );
        ui.add_space(12.0);

        help_card(ui, None, "Limites connues", |ui| {
            help_bullet(ui, "Une application sans fenêtre visible (icône de la zone de notification, service en arrière-plan) ou une application du Store hébergée par « Cadre d'application Windows » n'apparaît que lorsqu'elle joue ou enregistre du son ; les fenêtres système (bureau, barre des tâches) ne sont pas listées.");
            help_bullet(ui, "Les sons système de Windows ne sont pas routés par application.");
            help_bullet(ui, "Le volume d'une application se règle pour ses lectures en cours : une application qui n'a pas de lecture en cours n'a pas de curseur. Le volume d'un micro n'est pas réglable.");
            help_bullet(ui, "Le volume des sorties est commun à toutes les applications envoyées vers la même sortie ; pour baisser une seule application, utilisez son propre curseur.");
            help_bullet(ui, "Un profil agit sur les applications présentes au moment de son enregistrement. Les autres ne sont pas modifiées.");
            help_bullet(ui, "Si un appareil est débranché, l'application concernée affiche « Appareil introuvable » jusqu'à ce que vous choisissiez un autre appareil.");
            help_bullet(ui, "Le routage par application demande Windows 11. Le changement des appareils par défaut reste possible.");
            help_bullet(ui, "Le raccourci du panneau rapide n'agit que si AudioSplit est lancé (même masqué dans la zone de notification) ; il contient au moins Ctrl, Alt ou la touche Windows.");
            help_bullet(ui, "La remise à l'état d'origine de Windows se fait à la fermeture normale d'AudioSplit. Si le processus est tué de force (Gestionnaire des tâches), Windows peut conserver les routages jusqu'à la prochaine fermeture normale.");
            help_bullet(ui, "L'extension Chromium optionnelle (phase 2) se trouve dans le dossier « extension » du projet ; le README explique son installation en mode développeur.");
        });
    }
}

fn help_card(
    ui: &mut Ui,
    accent: Option<Color32>,
    heading: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    let frame = match accent {
        Some(color) => Frame::NONE
            .fill(theme::surface())
            .stroke(Stroke::new(1.0, color))
            .corner_radius(14)
            .inner_margin(Margin::same(18))
            .shadow(theme::card_shadow()),
        None => theme::card(),
    };
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(color) = accent {
            ui.horizontal(|ui| {
                // Petit trait de couleur à gauche du titre.
                let (rect, _) = ui.allocate_exact_size(vec2(4.0, 20.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, egui::CornerRadius::same(2), color);
                ui.label(
                    RichText::new(heading)
                        .size(15.5)
                        .strong()
                        .color(theme::text()),
                );
            });
        } else {
            ui.label(
                RichText::new(heading)
                    .size(15.5)
                    .strong()
                    .color(theme::text()),
            );
        }
        ui.add_space(8.0);
        add_contents(ui);
    });
}

fn help_paragraph(ui: &mut Ui, text: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .size(13.0)
                .color(theme::text_muted()),
        )
        .wrap(),
    );
}

fn help_step(ui: &mut Ui, number: u32, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 11.0, theme::accent_soft());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            theme::accent(),
        );
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .size(13.0)
                    .color(theme::text_muted()),
            )
            .wrap(),
        );
    });
}

fn help_bullet(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(14.0, 18.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 2.5, theme::accent_light());
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .size(13.0)
                    .color(theme::text_muted()),
            )
            .wrap(),
        );
    });
}
