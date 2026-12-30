/** What the parts of a drawn character and their colours are called in English, by the German name in the files of the heads. */
export const FIGURE: Record<string, string> = {
  Haut: "Skin", Haare: "Hair", Augen: "Eyes", Augenbrauen: "Eyebrows", Brauen: "Brows", Mund: "Mouth", Gesicht: "Face", Bart: "Beard", Brille: "Glasses", Kopfbedeckung: "Headwear", Kopf: "Head", Schmuck: "Jewellery", Oberteil: "Top", Kleidung: "Clothes",
  Ohne: "None", Passend: "Matching",

  Schwarz: "Black", Dunkelbraun: "Dark brown", Braun: "Brown", Dunkelblond: "Dark blond", Blond: "Blond", Kupfer: "Copper", Grau: "Grey", Dunkelgrau: "Dark grey", Weiß: "White", Türkis: "Turquoise", Rosa: "Pink", Violett: "Violet",
  Kobaltblau: "Cobalt blue", Himmelblau: "Sky blue", Marineblau: "Navy blue", Koralle: "Coral", Orange: "Orange", Goldgelb: "Golden yellow", Sand: "Sand", Grün: "Green", Bernstein: "Amber", Haselnuss: "Hazel", Blau: "Blue", Hellblau: "Light blue",
  Gold: "Gold", Silber: "Silver", Perlmutt: "Mother-of-pearl", Porzellan: "Porcelain", Hell: "Light", Beige: "Beige", Pfirsich: "Peach", Honig: "Honey", Oliv: "Olive", Dunkel: "Dark",

  Offen: "Open", Knopfaugen: "Button eyes", "Runde Augen": "Round eyes", "Große Augen": "Big eyes", "Hohe Augen": "Tall eyes", Klassisch: "Classic", Mandelaugen: "Almond eyes", Katzenaugen: "Cat eyes", "Sanfte Augen": "Gentle eyes",
  "Weiter Abstand": "Wide-set", "Tief liegend": "Deep-set", "Schmale Augen": "Narrow eyes", "Ohne Lidfalte": "Smooth lids", Schlupflider: "Hooded lids", "Mit Wimpern": "With lashes", "Lange Wimpern": "Long lashes", Lidstrich: "Eyeliner",
  "Lachende Augen": "Laughing eyes", Entspannt: "Relaxed", Schläfrig: "Sleepy", Seitenblick: "Sideways glance", Skeptisch: "Sceptical", Entschlossen: "Determined", Überrascht: "Surprised", Gütig: "Kind", Zwinkern: "Wink",
  "Fröhlich zu": "Closed and happy", "Ruhig zu": "Closed and calm", "Verträumt zu": "Closed and dreamy",
  Weich: "Soft", Sanft: "Gentle", Schmal: "Slim", Natürlich: "Natural", Gerade: "Straight", Rund: "Round", Schwungvoll: "Curved", Gehoben: "Lifted", Ruhig: "Calm", Fragend: "Questioning", Hochgezogen: "Raised", Kräftig: "Strong", Buschig: "Bushy",

  Lächeln: "Smile", Lachen: "Laugh", Grinsen: "Grin", "Breites Lächeln": "Broad smile", "Kleines Lächeln": "Small smile", "Schiefes Lächeln": "Crooked smile", Jubeln: "Cheer", Zahnlücke: "Tooth gap", "Zunge raus": "Tongue out", "Rote Lippen": "Red lips",
  Neutral: "Neutral", Nachdenklich: "Thoughtful", Staunen: "Amazed", Pfeifen: "Whistle",
  Sommersprossen: "Freckles", "Rote Wangen": "Red cheeks", Schönheitsfleck: "Beauty spot", Lachfalten: "Laugh lines", Falten: "Wrinkles", Narbe: "Scar", Bindi: "Bindi", Pflaster: "Plaster",

  Ohrstecker: "Ear studs", Kreolen: "Hoop earrings", Ohrhänger: "Drop earrings", Nasenring: "Nose ring", Halskette: "Necklace", Perlenkette: "Pearl necklace", Hörgerät: "Hearing aid",

  "T-Shirt": "T-shirt", Pullover: "Jumper", Kapuzenpulli: "Hoodie", Hemd: "Shirt", Karohemd: "Checked shirt", Bluse: "Blouse", Wickelbluse: "Wrap blouse", Poloshirt: "Polo shirt", "Hemd mit Krawatte": "Shirt and tie", "Hemd mit Weste": "Shirt and waistcoat",
  Anzug: "Suit", "Anzug mit Fliege": "Suit and bow tie", Blazer: "Blazer", Rollkragen: "Polo neck", "Pullover mit V-Ausschnitt": "V-neck jumper", Ringelpulli: "Striped jumper", Norwegerpulli: "Nordic jumper", Strickjacke: "Cardigan", Poncho: "Poncho",
  Fleecejacke: "Fleece jacket", Trainingsjacke: "Tracksuit top", Collegejacke: "Varsity jacket", Steppweste: "Quilted gilet", Jeansjacke: "Denim jacket", Lederjacke: "Leather jacket", Mantel: "Coat", Regenjacke: "Raincoat", "Pullover mit Schal": "Jumper and scarf",
  Tunika: "Tunic", Sporttrikot: "Sports shirt", Latzhose: "Dungarees", Kurta: "Kurta", Sari: "Sari", Kochjacke: "Chef's jacket", Arztkittel: "Doctor's coat", Arbeitskleidung: "Workwear", Warnweste: "High-vis vest", Ritterrüstung: "Knight's armour",
  Dinopulli: "Dinosaur jumper", Sternenpulli: "Star jumper", Herzpulli: "Heart jumper", Raketenpulli: "Rocket jumper", Bärenpulli: "Bear jumper", Trägerkleid: "Pinafore dress", Heldenumhang: "Hero's cape", Schlafanzug: "Pyjamas",
  Hosenträger: "Braces", "Bluse mit Brosche": "Blouse with a brooch", Strickweste: "Knitted waistcoat", "Jacke mit Schalkragen": "Shawl-collar cardigan",

  Dreitagebart: "Stubble", Konturbart: "Contoured beard", Vollbart: "Full beard", Rauschebart: "Bushy beard", "Langer Vollbart": "Long full beard", Schnurrbart: "Moustache", Zwirbelbart: "Handlebar moustache", Walrossbart: "Walrus moustache",
  Rundbart: "Circle beard", Musketierbart: "Musketeer beard", Kinnbart: "Goatee", Schifferbart: "Chinstrap beard", Koteletten: "Sideburns", Kaiserbart: "Imperial moustache",

  "Runde Brille": "Round glasses", "Eckige Brille": "Square glasses", Halbrandbrille: "Half-rim glasses", Katzenaugenbrille: "Cat-eye glasses", Schmetterlingsbrille: "Butterfly glasses", "Große Brille": "Big glasses", "Große eckige Brille": "Big square glasses",
  Sechseckbrille: "Hexagonal glasses", "Feine Brille": "Wire-rimmed glasses", Pilotenbrille: "Aviator glasses", Lesebrille: "Reading glasses", Sonnenbrille: "Sunglasses", "Runde Sonnenbrille": "Round sunglasses", Pilotensonnenbrille: "Aviator sunglasses",
  "Große Sonnenbrille": "Big sunglasses", Monokel: "Monocle", Augenklappe: "Eye patch", "Große Doppelstegbrille": "Big double-bridge glasses", Halbmondbrille: "Half-moon glasses", "Brille mit Kette": "Glasses on a chain",

  Raspelkurz: "Buzz cut", Kurz: "Short", Seitenscheitel: "Side parting", Undercut: "Undercut", Sidecut: "Side cut", Irokese: "Mohawk", Tolle: "Quiff", Zurückgekämmt: "Combed back", Strubbelig: "Tousled", "Kurz mit Pony": "Short with a fringe",
  Mittelscheitel: "Centre parting", Geheimratsecken: "Receding hairline", Haarkranz: "Ring of hair", "Kurze Locken": "Short curls", "Kurzer Afro": "Short afro", "Großer Afro": "Big afro", "Afro mit Zopf": "Afro puff", Cornrows: "Cornrows",
  "Kurze Locs": "Short locs", Twists: "Twists", "Lange Locs": "Long locs", "Lange Braids": "Long braids", Pixie: "Pixie cut", Bob: "Bob", "Long Bob": "Long bob", Longbob: "Long bob", "Bob mit Pony": "Bob with a fringe", "Welliger Bob": "Wavy bob",
  "Kurzer Fransenschnitt": "Short shaggy cut", Kinnlang: "Chin-length", Vokuhila: "Mullet", "Schulterlange Locken": "Shoulder-length curls", "Lang und glatt": "Long and straight", "Lang mit Pony": "Long with a fringe", "Lange Wellen": "Long waves",
  "Lang und wellig": "Long and wavy", "Lange Locken": "Long curls", "Halb offen": "Half up", Halboffen: "Half up", "Hoher Pferdeschwanz": "High ponytail", "Lockiger Pferdeschwanz": "Curly ponytail", "Tiefer Pferdeschwanz": "Low ponytail",
  "Zwei Zöpfe": "Pigtails", Flechtzopf: "Plait", "Zwei Flechtzöpfe": "Two plaits", Flechtkranz: "Braided crown", Dutt: "Bun", Haarknoten: "Top knot", "Zwei Dutts": "Space buns", Igelfrisur: "Spiky hair", "Kurz mit Wirbel": "Short with a cowlick",
  Topfschnitt: "Bowl cut", "Locken mit Pony": "Curls with a fringe", "Zwei Afro-Puffs": "Two afro puffs", "Offen mit Zöpfchen": "Loose with little plaits", Lang: "Long", "Tiefer Zopf": "Low ponytail", "Hohe Zöpfe": "High pigtails",
  "Hoher Seitenzopf": "High side ponytail", Affenschaukeln: "Looped plaits", Zurückgeföhnt: "Blow-dried back", "Lichtes Haar": "Thinning hair", "Krauser Haarkranz": "Ring of curls", Dauerwelle: "Perm", Wasserwelle: "Finger waves",
  Künstlermähne: "Artist's mane", Hochgesteckt: "Pinned up", Nackenknoten: "Low bun",

  Mütze: "Beanie", Bommelmütze: "Bobble hat", Winterfellmütze: "Trapper hat", Kappe: "Cap", "Kappe verkehrt": "Backwards cap", Fischerhut: "Bucket hat", Strohhut: "Straw hat", Filzhut: "Fedora", Cowboyhut: "Cowboy hat", Schiebermütze: "Flat cap",
  Baskenmütze: "Beret", Kopftuch: "Bandana", "Kopftuch unterm Kinn": "Headscarf tied under the chin", Hidschab: "Hijab", Turban: "Turban", Kufi: "Kufi", Kippa: "Kippah", Stirnband: "Headband", "Haarreif mit Schleife": "Hairband with a bow", Blumenkranz: "Flower crown",
  Kopfhörer: "Headphones", Fahrradhelm: "Bike helmet", Bauhelm: "Hard hat", Kochmütze: "Chef's hat", Ritterhelm: "Knight's helmet", Krone: "Crown", Bärenmütze: "Bear hat", Propellermütze: "Propeller cap", Katzenohren: "Cat ears", Papierhut: "Paper hat",
  Trachtenhut: "Alpine hat", Glockenhut: "Cloche hat", Flachkappe: "Ivy cap",
};
