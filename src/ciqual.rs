use crate::db::FoodItem;

/// Base nutritionnelle française intégrée (valeurs issues de la table ANSES Ciqual).
/// Recherche instantanée (0 ms), fonctionne hors ligne et garantit zéro 502 sur les aliments courants.
pub struct CiqualItem {
    pub id: &'static str,
    pub name: &'static str,
    pub tags: &'static str,
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub serving_g: f64,
    pub serving_label: &'static str,
}

macro_rules! item {
    ($id:expr, $name:expr, $tags:expr, $k:expr, $p:expr, $c:expr, $f:expr, $sg:expr, $sl:expr) => {
        CiqualItem {
            id: $id,
            name: $name,
            tags: $tags,
            kcal: $k,
            protein: $p,
            carbs: $c,
            fat: $f,
            serving_g: $sg,
            serving_label: $sl,
        }
    };
}

pub static CATALOG: &[CiqualItem] = &[
    // Fruits
    item!("ciq:pomme", "Pomme fraîche", "fruit golden gala pink lady", 54.0, 0.3, 12.0, 0.2, 150.0, "1 pomme (150 g)"),
    item!("ciq:banane", "Banane fraîche", "fruit", 90.0, 1.1, 20.5, 0.3, 120.0, "1 banane (120 g)"),
    item!("ciq:orange", "Orange fraîche", "fruit agrume", 47.0, 0.9, 9.5, 0.1, 150.0, "1 orange (150 g)"),
    item!("ciq:clementine", "Clémentine / Mandarine", "fruit agrume", 47.0, 0.8, 9.8, 0.2, 70.0, "1 clémentine (70 g)"),
    item!("ciq:poire", "Poire fraîche", "fruit", 55.0, 0.4, 12.0, 0.2, 160.0, "1 poire (160 g)"),
    item!("ciq:kiwi", "Kiwi frais", "fruit", 60.0, 1.1, 11.0, 0.6, 75.0, "1 kiwi (75 g)"),
    item!("ciq:fraise", "Fraises fraîches", "fruit rouge", 35.0, 0.7, 6.0, 0.3, 125.0, "1 bol (125 g)"),
    item!("ciq:framboise", "Framboises fraîches", "fruit rouge", 49.0, 1.2, 5.4, 0.6, 100.0, "100 g"),
    item!("ciq:myrtille", "Myrtilles fraîches", "fruit rouge", 58.0, 0.7, 12.0, 0.3, 100.0, "100 g"),
    item!("ciq:raisin", "Raisin frais", "fruit blanc noir", 72.0, 0.7, 16.5, 0.2, 120.0, "1 grappe (120 g)"),
    item!("ciq:peche", "Pêche / Nectarine", "fruit", 44.0, 0.9, 9.0, 0.2, 130.0, "1 pêche (130 g)"),
    item!("ciq:abricot", "Abricot frais", "fruit", 48.0, 0.9, 9.5, 0.2, 45.0, "1 abricot (45 g)"),
    item!("ciq:cerise", "Cerises fraîches", "fruit", 63.0, 1.0, 13.5, 0.2, 100.0, "100 g"),
    item!("ciq:melon", "Melon", "fruit", 34.0, 0.8, 6.8, 0.2, 200.0, "1/4 melon (200 g)"),
    item!("ciq:pasteque", "Pastèque", "fruit", 32.0, 0.6, 7.2, 0.1, 200.0, "1 tranche (200 g)"),
    item!("ciq:ananas", "Ananas frais", "fruit", 53.0, 0.5, 11.5, 0.1, 150.0, "2 tranches (150 g)"),
    item!("ciq:mangue", "Mangue fraîche", "fruit", 64.0, 0.7, 14.0, 0.3, 150.0, "1/2 mangue (150 g)"),
    item!("ciq:avocat", "Avocat frais", "fruit legume gras", 160.0, 2.0, 1.8, 14.7, 100.0, "1/2 avocat (100 g)"),
    item!("ciq:compote", "Compote de pomme sans sucre ajouté", "fruit dessert", 58.0, 0.3, 13.0, 0.2, 100.0, "1 pot (100 g)"),
    item!("ciq:dattes", "Dattes séchées", "fruit sec", 287.0, 2.2, 66.0, 0.4, 25.0, "2 dattes (25 g)"),
    // Légumes
    item!("ciq:tomate", "Tomate fraîche", "legume salade", 19.0, 0.9, 2.8, 0.2, 120.0, "1 tomate (120 g)"),
    item!("ciq:tomate-cerise", "Tomates cerises", "legume salade", 24.0, 0.9, 3.8, 0.2, 100.0, "100 g"),
    item!("ciq:concombre", "Concombre cru", "legume salade", 13.0, 0.6, 2.0, 0.1, 100.0, "100 g"),
    item!("ciq:salade", "Salade verte (laitue, mâche, roquette)", "legume crudite", 16.0, 1.3, 1.6, 0.2, 50.0, "1 bol (50 g)"),
    item!("ciq:carotte", "Carotte crue", "legume", 40.0, 0.8, 7.6, 0.2, 100.0, "1 carotte (100 g)"),
    item!("ciq:courgette", "Courgette cuite", "legume", 17.0, 1.1, 2.1, 0.2, 150.0, "1 portion (150 g)"),
    item!("ciq:brocoli", "Brocoli cuit", "legume", 34.0, 2.8, 3.2, 0.4, 150.0, "1 portion (150 g)"),
    item!("ciq:haricot-vert", "Haricots verts cuits", "legume", 31.0, 1.8, 4.1, 0.2, 150.0, "1 portion (150 g)"),
    item!("ciq:epinard", "Épinards cuits", "legume", 26.0, 2.9, 1.4, 0.4, 150.0, "1 portion (150 g)"),
    item!("ciq:champignon", "Champignons de Paris", "legume", 22.0, 2.6, 1.5, 0.3, 100.0, "100 g"),
    item!("ciq:poivron", "Poivron cru (rouge, jaune, vert)", "legume", 29.0, 0.9, 5.2, 0.2, 120.0, "1/2 poivron (120 g)"),
    item!("ciq:oignon", "Oignon", "legume", 39.0, 1.1, 7.5, 0.1, 80.0, "1 oignon (80 g)"),
    item!("ciq:aubergine", "Aubergine cuite", "legume", 32.0, 0.9, 5.5, 0.2, 150.0, "1 portion (150 g)"),
    item!("ciq:chou-fleur", "Chou-fleur cuit", "legume", 24.0, 1.9, 2.4, 0.3, 150.0, "1 portion (150 g)"),
    item!("ciq:petit-pois", "Petits pois cuits", "legume", 78.0, 5.2, 10.5, 0.4, 120.0, "1 portion (120 g)"),
    item!("ciq:mais", "Maïs doux en conserve", "legume salade", 95.0, 2.9, 16.5, 1.4, 100.0, "100 g"),
    item!("ciq:betterave", "Betterave rouge cuite", "legume", 43.0, 1.6, 7.8, 0.1, 100.0, "100 g"),
    item!("ciq:poireau", "Poireau cuit", "legume", 28.0, 1.3, 4.0, 0.2, 150.0, "150 g"),
    item!("ciq:ratatouille", "Ratatouille cuisinée", "legume plat", 58.0, 1.3, 5.2, 3.2, 200.0, "1 portion (200 g)"),
    item!("ciq:soupe-legumes", "Soupe / Velouté de légumes", "legume potage", 36.0, 1.1, 5.0, 1.0, 250.0, "1 bol (250 g)"),
    // Viandes & volailles
    item!("ciq:poulet-blanc", "Blanc / Filet de poulet cuit", "viande volaille escalope proteine", 151.0, 31.0, 0.0, 3.0, 150.0, "1 filet (150 g)"),
    item!("ciq:poulet-cru", "Blanc de poulet cru", "viande volaille escalope", 114.0, 23.5, 0.0, 1.8, 150.0, "1 filet (150 g)"),
    item!("ciq:poulet-cuisse", "Cuisse de poulet rôtie (sans peau)", "viande volaille", 172.0, 25.0, 0.0, 8.0, 150.0, "1 cuisse (150 g)"),
    item!("ciq:dinde-escalope", "Escalope de dinde cuite", "viande volaille", 142.0, 30.0, 0.0, 2.2, 150.0, "1 escalope (150 g)"),
    item!("ciq:steak-hache-5", "Steak haché bœuf 5% MG cuit", "viande boeuf", 152.0, 26.5, 0.0, 5.0, 125.0, "1 steak (125 g)"),
    item!("ciq:steak-hache-15", "Steak haché bœuf 15% MG cuit", "viande boeuf", 235.0, 24.5, 0.0, 15.0, 125.0, "1 steak (125 g)"),
    item!("ciq:bavette", "Bœuf grillé (bavette, rumsteck, faux-filet)", "viande boeuf steak", 176.0, 28.0, 0.0, 7.0, 150.0, "1 steak (150 g)"),
    item!("ciq:jambon-blanc", "Jambon blanc cuit découenné dégraissé", "viande porc charcuterie", 112.0, 21.0, 0.8, 2.8, 45.0, "1 tranche (45 g)"),
    item!("ciq:jambon-cru", "Jambon cru / Serrano / Parme", "viande porc charcuterie", 232.0, 28.0, 0.5, 13.0, 30.0, "2 tranches (30 g)"),
    item!("ciq:blanc-dinde", "Blanc de dinde / poulet en tranches", "charcuterie volaille", 104.0, 21.5, 1.0, 1.5, 40.0, "1 tranche (40 g)"),
    item!("ciq:lardons", "Lardons fumés cuits", "viande porc charcuterie", 290.0, 19.0, 0.5, 24.0, 50.0, "50 g"),
    item!("ciq:saucisson", "Saucisson sec", "charcuterie porc", 418.0, 27.0, 1.5, 34.0, 30.0, "6 tranches (30 g)"),
    item!("ciq:porc-filet", "Filet mignon de porc cuit", "viande porc", 156.0, 27.0, 0.0, 5.2, 150.0, "1 portion (150 g)"),
    item!("ciq:veau-escalope", "Escalope de veau cuite", "viande veau", 160.0, 28.0, 0.0, 5.0, 150.0, "1 escalope (150 g)"),
    item!("ciq:merguez", "Merguez grillée", "viande saucisse barbecue", 290.0, 18.0, 1.5, 23.5, 65.0, "1 merguez (65 g)"),
    item!("ciq:chipolata", "Chipolata grillée", "viande saucisse barbecue", 280.0, 17.5, 1.0, 23.0, 65.0, "1 saucisse (65 g)"),
    // Poissons & fruits de mer
    item!("ciq:saumon-cuit", "Saumon cuit (pavé, filet)", "poisson gras omega3", 206.0, 22.5, 0.0, 13.0, 130.0, "1 pavé (130 g)"),
    item!("ciq:saumon-fume", "Saumon fumé", "poisson", 182.0, 22.0, 0.2, 10.5, 40.0, "1 tranche (40 g)"),
    item!("ciq:thon-naturel", "Thon au naturel en boîte (égoutté)", "poisson conserve", 112.0, 25.5, 0.0, 1.0, 100.0, "1 petite boîte (100 g)"),
    item!("ciq:cabillaud", "Cabillaud / Colin / Lieu cuit", "poisson blanc", 92.0, 21.0, 0.0, 0.8, 150.0, "1 filet (150 g)"),
    item!("ciq:sardines-huile", "Sardines à l'huile (égouttées)", "poisson conserve", 215.0, 24.0, 0.0, 13.0, 90.0, "1 boîte (90 g)"),
    item!("ciq:maquereau", "Maquereau filet", "poisson", 210.0, 20.5, 0.0, 14.0, 120.0, "1 filet (120 g)"),
    item!("ciq:crevettes", "Crevettes cuites décortiquées", "fruits de mer poisson", 93.0, 20.5, 0.5, 1.0, 100.0, "100 g"),
    item!("ciq:surimi", "Bâtonnets de surimi", "poisson", 98.0, 8.5, 11.5, 2.0, 60.0, "4 bâtonnets (60 g)"),
    item!("ciq:truite", "Truite filet cuit", "poisson", 148.0, 22.5, 0.0, 6.2, 140.0, "1 filet (140 g)"),
    // Œufs & protéines végétales
    item!("ciq:oeuf", "Œuf entier (dur, coque, au plat)", "oeufs proteine", 145.0, 12.7, 0.7, 10.2, 60.0, "1 œuf (60 g)"),
    item!("ciq:oeuf-blanc", "Blanc d'œuf", "oeufs proteine", 48.0, 10.8, 0.7, 0.1, 35.0, "1 blanc (35 g)"),
    item!("ciq:omelette", "Omelette nature", "oeufs", 168.0, 11.5, 0.8, 13.0, 130.0, "2 œufs (130 g)"),
    item!("ciq:tofu", "Tofu nature ferme", "vegetal soja proteine", 132.0, 14.0, 1.8, 7.5, 125.0, "1/2 bloc (125 g)"),
    item!("ciq:lentilles", "Lentilles cuites", "legumineuse feculent", 116.0, 9.0, 16.5, 0.5, 150.0, "1 portion (150 g)"),
    item!("ciq:pois-chiches", "Pois chiches cuits", "legumineuse", 148.0, 8.2, 21.0, 2.5, 150.0, "1 portion (150 g)"),
    item!("ciq:haricots-rouges", "Haricots rouges cuits", "legumineuse", 118.0, 8.4, 17.0, 0.6, 150.0, "1 portion (150 g)"),
    item!("ciq:houmous", "Houmous", "pois chiches tartinade", 250.0, 7.5, 14.0, 18.0, 40.0, "2 c. à s. (40 g)"),
    item!("ciq:whey", "Protéine Whey en poudre", "proteine shaker sport", 390.0, 78.0, 7.0, 5.5, 30.0, "1 dose (30 g)"),
    // Produits laitiers & fromages
    item!("ciq:skyr", "Skyr nature 0%", "yaourt fromage blanc laitier proteine", 62.0, 10.0, 4.0, 0.2, 150.0, "1 pot (150 g)"),
    item!("ciq:fromage-blanc-0", "Fromage blanc 0% MG", "laitier yaourt proteine", 46.0, 7.8, 3.8, 0.1, 150.0, "1 bol (150 g)"),
    item!("ciq:fromage-blanc-3", "Fromage blanc 3% MG", "laitier yaourt", 72.0, 7.5, 3.8, 3.0, 150.0, "1 bol (150 g)"),
    item!("ciq:yaourt-nature", "Yaourt nature classique", "laitier", 58.0, 4.0, 4.8, 2.5, 125.0, "1 pot (125 g)"),
    item!("ciq:yaourt-grec", "Yaourt à la grecque", "laitier", 118.0, 5.2, 4.2, 9.0, 125.0, "1 pot (125 g)"),
    item!("ciq:lait-demi", "Lait demi-écrémé", "laitier boisson", 46.0, 3.2, 4.8, 1.6, 200.0, "1 verre (200 ml)"),
    item!("ciq:lait-ecreme", "Lait écrémé", "laitier boisson", 34.0, 3.3, 4.9, 0.1, 200.0, "1 verre (200 ml)"),
    item!("ciq:lait-amande", "Boisson végétale amande sans sucre", "lait vegetal", 15.0, 0.5, 0.3, 1.2, 200.0, "1 verre (200 ml)"),
    item!("ciq:lait-avoine", "Boisson végétale avoine", "lait vegetal", 45.0, 0.8, 7.0, 1.5, 200.0, "1 verre (200 ml)"),
    item!("ciq:emmental", "Emmental / Comté / Gruyère", "fromage rape", 385.0, 28.0, 0.5, 30.0, 30.0, "1 portion (30 g)"),
    item!("ciq:mozzarella", "Mozzarella boule", "fromage", 252.0, 18.5, 1.0, 19.5, 60.0, "1/2 boule (60 g)"),
    item!("ciq:feta", "Feta", "fromage salade", 268.0, 15.5, 1.0, 22.5, 40.0, "40 g"),
    item!("ciq:camembert", "Camembert / Brie", "fromage", 290.0, 20.5, 0.5, 23.0, 30.0, "1/8 (30 g)"),
    item!("ciq:chevre", "Fromage de chèvre (bûche)", "fromage", 300.0, 19.0, 1.0, 24.5, 30.0, "1 rondelle (30 g)"),
    item!("ciq:parmesan", "Parmesan râpé", "fromage pates", 402.0, 35.5, 0.5, 29.0, 15.0, "1 c. à s. (15 g)"),
    item!("ciq:st-moret", "Fromage frais à tartiner (St Môret, Philadelphia)", "fromage tartine", 215.0, 7.5, 3.2, 19.0, 25.0, "1 portion (25 g)"),
    item!("ciq:cottage", "Cottage cheese", "fromage proteine", 96.0, 11.5, 3.2, 4.2, 100.0, "100 g"),
    // Pains, céréales & féculents
    item!("ciq:baguette", "Pain baguette classique", "pain boulangerie", 275.0, 8.8, 56.0, 1.2, 50.0, "1/5 baguette (50 g)"),
    item!("ciq:pain-complet", "Pain complet / aux céréales", "pain boulangerie", 255.0, 9.5, 46.0, 2.5, 40.0, "1 tranche (40 g)"),
    item!("ciq:pain-mie", "Pain de mie (nature ou complet)", "pain toast", 268.0, 8.5, 47.0, 4.5, 35.0, "1 tranche (35 g)"),
    item!("ciq:biscotte", "Biscotte", "pain petit dejeuner", 405.0, 11.5, 73.0, 6.5, 18.0, "2 biscottes (18 g)"),
    item!("ciq:flocons-avoine", "Flocons d'avoine (secs)", "cereales porridge petit dejeuner", 374.0, 13.5, 59.0, 7.0, 50.0, "50 g"),
    item!("ciq:muesli", "Muesli sans sucre ajouté", "cereales petit dejeuner", 375.0, 10.5, 62.0, 7.5, 50.0, "1 bol (50 g)"),
    item!("ciq:riz-cuit", "Riz blanc / basmati cuit", "feculent", 132.0, 2.7, 29.0, 0.3, 150.0, "1 portion (150 g)"),
    item!("ciq:riz-cru", "Riz blanc / basmati cru", "feculent", 355.0, 7.2, 78.0, 0.8, 70.0, "70 g cru"),
    item!("ciq:riz-complet-cuit", "Riz complet cuit", "feculent", 125.0, 2.8, 25.5, 1.0, 150.0, "1 portion (150 g)"),
    item!("ciq:pates-cuites", "Pâtes cuites (spaghetti, penne, coquillettes)", "feculent", 148.0, 5.2, 29.5, 0.8, 180.0, "1 assiette (180 g)"),
    item!("ciq:pates-crues", "Pâtes crues (sèches)", "feculent", 362.0, 12.5, 72.0, 1.8, 80.0, "80 g crues"),
    item!("ciq:pates-completes-cuites", "Pâtes complètes cuites", "feculent", 142.0, 5.8, 26.5, 1.0, 180.0, "1 assiette (180 g)"),
    item!("ciq:pomme-de-terre", "Pomme de terre cuite (vapeur / eau)", "feculent patate", 82.0, 2.0, 17.5, 0.1, 200.0, "2 pommes de terre (200 g)"),
    item!("ciq:patate-douce", "Patate douce cuite", "feculent", 86.0, 1.6, 18.5, 0.1, 200.0, "1 patate douce (200 g)"),
    item!("ciq:frites", "Frites (au four ou friteuse)", "pomme de terre fast food", 265.0, 3.5, 34.0, 12.5, 150.0, "1 portion (150 g)"),
    item!("ciq:puree", "Purée de pommes de terre maison", "feculent", 98.0, 2.3, 14.5, 3.2, 200.0, "1 portion (200 g)"),
    item!("ciq:semoule-cuite", "Semoule / Couscous cuit", "feculent", 145.0, 4.8, 29.0, 0.6, 150.0, "1 portion (150 g)"),
    item!("ciq:quinoa-cuit", "Quinoa cuit", "feculent", 125.0, 4.4, 21.5, 2.0, 150.0, "1 portion (150 g)"),
    item!("ciq:boulgour-cuit", "Boulgour / Ebly cuit", "feculent ble", 120.0, 4.0, 23.0, 0.5, 150.0, "1 portion (150 g)"),
    item!("ciq:wrap", "Galette tortilla / Wrap blé", "pain sandwich", 308.0, 8.2, 51.0, 7.2, 60.0, "1 wrap (60 g)"),
    item!("ciq:galette-riz", "Galette de riz soufflé", "collation snack", 385.0, 8.0, 80.0, 2.8, 16.0, "2 galettes (16 g)"),
    // Matières grasses, sauces & oléagineux
    item!("ciq:huile-olive", "Huile d'olive (ou colza, tournesol)", "matiere grasse cuisson", 900.0, 0.0, 0.0, 100.0, 10.0, "1 c. à s. (10 g)"),
    item!("ciq:beurre", "Beurre doux ou demi-sel", "matiere grasse tartine", 745.0, 0.7, 0.6, 82.0, 10.0, "1 noisette (10 g)"),
    item!("ciq:creme-fraiche", "Crème fraîche épaisse 30% MG", "sauce laitier", 295.0, 2.3, 3.0, 30.5, 30.0, "1 c. à s. (30 g)"),
    item!("ciq:creme-legere", "Crème fraîche légère 15% MG", "sauce laitier", 165.0, 2.7, 4.0, 15.0, 30.0, "1 c. à s. (30 g)"),
    item!("ciq:mayonnaise", "Mayonnaise", "sauce", 680.0, 1.2, 2.5, 74.0, 15.0, "1 c. à s. (15 g)"),
    item!("ciq:ketchup", "Ketchup", "sauce tomate", 108.0, 1.3, 24.0, 0.2, 15.0, "1 c. à s. (15 g)"),
    item!("ciq:moutarde", "Moutarde de Dijon", "sauce condiment", 150.0, 7.0, 5.5, 10.5, 10.0, "1 c. à c. (10 g)"),
    item!("ciq:vinaigrette", "Vinaigrette classique", "sauce salade", 450.0, 0.5, 3.0, 48.0, 15.0, "1 c. à s. (15 g)"),
    item!("ciq:pesto", "Sauce pesto basilic", "sauce pates", 440.0, 5.0, 7.0, 43.0, 30.0, "1 c. à s. (30 g)"),
    item!("ciq:sauce-tomate", "Sauce tomate cuisinée (bolognaise / basilic)", "sauce pates", 55.0, 1.6, 7.0, 2.0, 100.0, "100 g"),
    item!("ciq:amandes", "Amandes entières", "oleagineux noix snack", 610.0, 21.5, 9.5, 52.0, 25.0, "1 poignée (25 g)"),
    item!("ciq:noix", "Noix cerneaux", "oleagineux snack", 685.0, 15.0, 7.0, 65.0, 25.0, "1 poignée (25 g)"),
    item!("ciq:noix-cajou", "Noix de cajou", "oleagineux snack", 585.0, 18.0, 27.0, 44.0, 25.0, "1 poignée (25 g)"),
    item!("ciq:cacahuetes", "Cacahuètes / Arachides", "oleagineux apero", 600.0, 25.5, 10.5, 50.0, 25.0, "1 poignée (25 g)"),
    item!("ciq:beurre-cacahuete", "Beurre de cacahuète 100%", "oleagineux tartine", 605.0, 26.0, 12.0, 50.0, 15.0, "1 c. à s. (15 g)"),
    // Sucré, boulangerie, boissons & plats courants
    item!("ciq:croissant", "Croissant au beurre", "viennoiserie boulangerie petit dejeuner", 415.0, 8.2, 46.0, 22.0, 55.0, "1 croissant (55 g)"),
    item!("ciq:pain-chocolat", "Pain au chocolat / Chocolatine", "viennoiserie boulangerie petit dejeuner", 425.0, 7.8, 47.0, 23.0, 65.0, "1 pièce (65 g)"),
    item!("ciq:brioche", "Brioche tranchée", "viennoiserie petit dejeuner", 365.0, 8.5, 52.0, 13.0, 40.0, "1 tranche (40 g)"),
    item!("ciq:miel", "Miel", "sucre petit dejeuner", 322.0, 0.4, 80.0, 0.0, 15.0, "1 c. à s. (15 g)"),
    item!("ciq:confiture", "Confiture de fruits", "sucre petit dejeuner", 252.0, 0.5, 61.0, 0.1, 20.0, "1 c. à s. (20 g)"),
    item!("ciq:pate-tartiner", "Pâte à tartiner chocolat noisette", "nutella sucre", 539.0, 6.3, 57.5, 30.9, 15.0, "1 c. à s. (15 g)"),
    item!("ciq:chocolat-noir", "Chocolat noir 70%", "sucre dessert", 565.0, 8.5, 34.0, 42.0, 20.0, "2 carrés (20 g)"),
    item!("ciq:chocolat-lait", "Chocolat au lait", "sucre dessert", 545.0, 7.0, 55.0, 32.0, 20.0, "2 carrés (20 g)"),
    item!("ciq:sucre", "Sucre blanc / cassonade", "sucre", 400.0, 0.0, 100.0, 0.0, 5.0, "1 morceau (5 g)"),
    item!("ciq:cafe", "Café noir (expresso, allongé)", "boisson", 2.0, 0.1, 0.2, 0.0, 100.0, "1 tasse (100 ml)"),
    item!("ciq:cappuccino", "Cappuccino / Café au lait", "boisson", 45.0, 2.5, 4.5, 1.8, 200.0, "1 tasse (200 ml)"),
    item!("ciq:jus-orange", "Jus d'orange 100% pur jus", "boisson fruit", 44.0, 0.7, 9.8, 0.1, 200.0, "1 verre (200 ml)"),
    item!("ciq:cola", "Soda cola sucré", "boisson coca", 42.0, 0.0, 10.6, 0.0, 330.0, "1 canette (330 ml)"),
    item!("ciq:biere", "Bière blonde (5°)", "alcool boisson", 43.0, 0.4, 3.5, 0.0, 250.0, "1 demi (250 ml)"),
    item!("ciq:vin", "Vin rouge / blanc / rosé (12°)", "alcool boisson", 82.0, 0.1, 2.0, 0.0, 125.0, "1 verre (125 ml)"),
    item!("ciq:pizza-margherita", "Pizza Margherita", "plat italien", 242.0, 10.5, 29.0, 9.2, 350.0, "1 pizza (350 g)"),
    item!("ciq:burger", "Burger bœuf fromage maison / resto", "plat fast food", 255.0, 14.5, 21.0, 12.5, 220.0, "1 burger (220 g)"),
    item!("ciq:sandwich-jambon", "Sandwich jambon beurre baguette", "plat boulangerie", 255.0, 10.5, 33.0, 8.8, 170.0, "1 sandwich (170 g)"),
    item!("ciq:quiche-lorraine", "Quiche lorraine", "plat tarte", 285.0, 10.5, 21.0, 17.5, 160.0, "1 part (160 g)"),
    item!("ciq:crepe", "Crêpe au froment nature", "dessert gouter", 215.0, 7.0, 30.0, 7.2, 60.0, "1 crêpe (60 g)"),
    item!("ciq:sushi", "Sushi saumon / Maki", "plat japonais riz poisson", 152.0, 6.5, 25.0, 2.8, 180.0, "6 pièces (180 g)"),
    item!("ciq:salade-cesar", "Salade César au poulet", "plat salade", 145.0, 10.5, 7.5, 8.2, 280.0, "1 assiette (280 g)"),
    item!("ciq:kebab", "Sandwich kebab (pain, viande, crudités, sauce)", "plat fast food", 230.0, 12.0, 22.0, 10.5, 350.0, "1 kebab (350 g)"),
    item!("ciq:lasagnes", "Lasagnes à la bolognaise", "plat pates", 155.0, 8.2, 14.5, 7.0, 300.0, "1 part (300 g)"),
    item!("ciq:poke-bowl", "Poke bowl saumon avocat riz", "plat japonais", 155.0, 8.5, 18.0, 5.2, 350.0, "1 bol (350 g)"),
];

/// Normalise une chaîne pour la recherche (minuscules + suppression des accents français).
pub fn fold_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let mapped = match ch {
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'Ç' | 'ç' => 'c',
            'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' => 'e',
            'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'i',
            'Ñ' | 'ñ' => 'n',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'u',
            'Ý' | 'Ÿ' | 'ý' | 'ÿ' => 'y',
            'Œ' | 'œ' => {
                out.push_str("oe");
                continue;
            }
            'Æ' | 'æ' => {
                out.push_str("ae");
                continue;
            }
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
                continue;
            }
        };
        out.push(mapped);
    }
    out
}

pub fn score_match(haystack: &str, query_tokens: &[String]) -> Option<i32> {
    if query_tokens.is_empty() {
        return None;
    }
    let norm = fold_str(haystack);
    let mut score = 0;
    for tok in query_tokens {
        if let Some(pos) = norm.find(tok.as_str()) {
            if pos == 0 {
                score += 40;
            } else if norm[..pos].ends_with(|c: char| !c.is_alphanumeric()) {
                score += 25;
            } else {
                score += 10;
            }
        } else {
            return None;
        }
    }
    // Bonus léger pour les noms courts (plus proches d'une correspondance exacte)
    score += (60 - norm.len().min(60) as i32) / 6;
    Some(score)
}

pub fn tokenize(query: &str) -> Vec<String> {
    fold_str(query)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(String::from)
        .collect()
}

pub fn search(query: &str, limit: usize) -> Vec<FoodItem> {
    let tokens = tokenize(query);
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(i32, &CiqualItem)> = Vec::new();
    for it in CATALOG {
        let name_score = score_match(it.name, &tokens).map(|s| s + 30);
        let full = format!("{} {}", it.name, it.tags);
        let full_score = score_match(&full, &tokens);
        if let Some(s) = name_score.or(full_score) {
            scored.push((s, it));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(b.1.name)));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, it)| FoodItem {
            key: it.id.to_string(),
            ean: it.id.to_string(),
            name: it.name.to_string(),
            brand: "Base française (Ciqual)".to_string(),
            image: String::new(),
            kcal_100g: it.kcal,
            protein_100g: it.protein,
            carbs_100g: it.carbs,
            fat_100g: it.fat,
            serving_grams: Some(it.serving_g),
            serving_size: it.serving_label.to_string(),
            source: "ciqual".to_string(),
            is_favorite: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_accented_and_unaccented_foods() {
        let res = search("oeuf", 5);
        assert!(!res.is_empty());
        assert!(res[0].name.contains("Œuf"));

        let res2 = search("poulet", 5);
        assert!(res2.iter().any(|f| f.name.contains("poulet")));
    }
}
