# Hacking et Forensic - Développez vos propres outils en Rust

Portage en Rust des outils Python du livre **« Hacking et Forensic - Développez vos propres outils en Python »** de Franck Ebel (Éditions ENI).

## Structure

Chaque outil est un binaire Rust, dans un répertoire du même nom. Les tableaux donnent ses arguments, entre crochets quand ils sont facultatifs, et ce qu'il fait. Quelques outils réutilisent le code d'un autre : `exo17` celui d'`exo16`, `exo30`, `exo31` et `exo31b` celui d'`exo29`, `exo39` et `script13` celui d'`exo38`, `exo06_ftp_fuzzer` celui d'`exo05_http_fuzzer`. Certains scripts du livre [ne sont pas portés](#scripts-non-portés).

### Chapitre 1 - Le réseau

#### Sockets
| Outil et arguments | Description |
|---|---|
| `exo01_socket_connect` | Ouvre une connexion TCP vers www.google.com:80 et affiche l'adresse jointe |
| `exo02_http_get` | Envoie une requête HTTP GET à www.google.com et affiche une seule lecture, 2048 octets au plus |
| `exo03_http_get_loop` | Envoie la même requête et affiche la réponse entière, lue en boucle |
| `exo04_socket_error_handling <hôte> <port> <fichier>` | Demande un fichier à un serveur HTTP ; chaque étape en échec a son message et donne le code de sortie 1. Le fichier est envoyé tel quel après GET, par exemple `/index.html` |
| `exo05_ftp_raw` | Ouvre une session FTP anonyme sur ftp.gnu.org (USER, PASS, HELP, QUIT) et affiche les réponses, sauf celle à QUIT |
| `exo06_udp_client <hôte> <port>` | Envoie en UDP une ligne lue au clavier et affiche les réponses jusqu'à Ctrl-C |
| `exo07_tcp_server` | Écoute sur le port 5555 et affiche l'adresse de chaque client jusqu'à Ctrl-C |
| `exo08_tcp_accept` | Écoute sur le port 5555, accepte un client, affiche son adresse et se termine |
| `exo09_chat_server` | Discute avec un client TCP (`nc <hôte> 5555`) jusqu'à ce qu'il envoie « fin » ou se déconnecte |
| `exo10_remote_shell [adresse:port]` | Ouvre un shell `/bin/sh` au client qui envoie « root » (Unix seulement). Écoute sur 127.0.0.1:1338 ; pour accepter les autres machines, comme dans le livre, donner `0.0.0.0:1338`. Une commande en cours peut survivre au départ du client |

#### DNS
| Outil et arguments | Description |
|---|---|
| `exo11_dns_lookup [hôte]` | Affiche les adresses IPv4 et IPv6 d'un nom |
| `exo12_dns_all_entries [hôte]` | Affiche une entrée numérotée par adresse et par protocole (TCP, UDP, RAW) |
| `exo13_dns_tcp_only [hôte]` | Affiche les seules entrées TCP, numérotées, sans contacter la cible |
| `exo14_reverse_dns [adresse IP]` | Affiche le nom d'une adresse IP selon la configuration de la machine, `/etc/hosts` compris |
| `exo15_dns_query [nom]` | Affiche les enregistrements CNAME, SOA, NS, A, AAAA, MX, PTR, SRV, TXT et CAA d'un nom, demandés aux serveurs DNS de la machine |
| `exo16_dns_authoritative [nom]` | Trouve les serveurs de noms du domaine et leur demande directement les mêmes enregistrements |
| `exo17_dns_formatted [nom ou adresse IP]` | Met en forme la recherche d'`exo16`, puis affiche un bloc par serveur de noms, serveur de messagerie ou alias rencontré et, pour une adresse IP, par machine trouvée |

Sans argument, ces outils cherchent www.google.com, et `exo14` le nom de 8.8.8.8.

#### FTP
| Outil et arguments | Description |
|---|---|
| `exo18_ftp_connect` | Se connecte en anonyme à ftp.gnu.org et affiche la bannière et le répertoire courant |
| `exo19_ftp_ascii_download` | Télécharge `welcome.msg` de ftp.gnu.org en mode ASCII, dans le dossier courant |
| `exo20_ftp_binary_download` | Télécharge le même fichier en binaire dans `download.txt` et affiche la progression |
| `exo21_ftp_upload <serveur[:port]> <user> <pass> <fichier> [dossier distant]` | Envoie un fichier en binaire. Le mot de passe est visible dans la liste des processus |
| `exo22_ftp_nlst` | Compte, trie et affiche les noms à la racine de ftp.gnu.org (NLST) |
| `exo23_ftp_dir` | Affiche la liste détaillée de la même racine (LIST) et le nombre d'entrées |
| `exo24_ftp_recursive_download <serveur[:port]> <dossier distant>` | Copie un dossier et ses sous-dossiers dans `ftp_download`. Les liens sont signalés mais pas suivis. Une ligne de liste non reconnue est signalée et donne le code de sortie 1 ; l'outil s'arrête au premier fichier refusé |

#### Web / HTTP
| Outil et arguments | Description |
|---|---|
| `exo25_web_source [url]` | Affiche le code source d'une page web, octet pour octet (http://www.google.com par défaut) |
| `exo26_http_get_params` | Demande une URL, une variable et une donnée, puis affiche l'URL de la requête GET sans l'envoyer |
| `exo27_http_post <requête>` | Envoie une recherche en POST à fr.search.yahoo.com et enregistre la réponse dans `resultat.html` |
| `exo28_http_auth <url>` | Affiche l'URL finale, les en-têtes et le contenu d'une page ; demande les identifiants si le serveur exige une authentification Basic |

#### Parsing HTML
| Outil et arguments | Description |
|---|---|
| `exo29_html_title_parser [fichier ou url]` | Affiche le titre d'une page HTML |
| `exo30_html_entity_parser [fichier ou url]` | Affiche le titre, entités décodées (`&amp;` donne `&`) |
| `exo31_html_charref_parser [fichier ou url]` | Affiche le titre, références de caractères décodées (`&#174;` donne `®`) |
| `exo31b_html_links [fichier ou url]` | Liste les liens d'une page, avec leur texte et leur adresse, sauf ceux placés dans `<noscript>` |

Sans argument, ces outils ouvrent http://www.google.com.

#### Email
| Outil et arguments | Description |
|---|---|
| `exo32_smtp_send <serveur[:port]> <from> <to[,to...]>` | Envoie le texte lu sur l'entrée standard à un ou plusieurs destinataires |
| `exo33_smtp_headers <serveur[:port]> <from> <to> <sujet> <date> <message>` | Envoie un message avec le sujet, la date (transmise telle quelle) et le texte choisis, et un Message-ID généré |
| `exo34_smtp_attachment <serveur[:port]> <from> <to> <fichier>` | Envoie un fichier joint. Son type MIME est déduit de l'extension, sauf pour un courriel (`.eml`, `.mht`), joint comme un fichier quelconque |
| `exo35_email_analyzer < message.eml` | Affiche les en-têtes, le sujet et le corps décodé d'un courriel. Un message multipart est refusé, comme dans le livre |
| `exo36_email_date < message.eml` | Affiche en heure locale la date d'envoi d'un courriel. Une date sans fuseau, ou au fuseau inconnu (CET, CEST...), est refusée ; le livre la suppose locale |
| `exo37_smtp_debug <serveur[:port]> <from> <to> [to...]` | Envoie un message de test et affiche tout le dialogue avec le serveur |
| `exo38_pop3_retrieve <serveur[:port]> <user> <pass>` | Affiche le nombre et la taille des messages d'une boîte POP3, puis chaque message |
| `exo39_pop3_monitor <serveur[:port]> <user> <pass> <expéditeur>` | Signale les messages dont l'expéditeur contient l'adresse donnée |

Les outils SMTP parlent en clair et exigent un serveur qui accepte EHLO et répond en ASCII ou en UTF-8. `exo38` et `exo39` envoient le mot de passe en clair, comme dans le livre.

#### SSL
| Outil et arguments | Description |
|---|---|
| `exo40_ssl_connect [hôte[:port]]` | Ouvre une connexion TLS et affiche la page d'accueil (www.google.com par défaut). Contrairement au livre, le certificat est vérifié |
| `exo41_ssl_cert_verify <autorité.pem> <hôte[:port]>` | Vérifie le certificat d'un serveur avec un fichier d'autorité, affiche les champs du sujet et de l'émetteur, puis la page d'accueil. Contrairement à l'exemple du livre, l'hôte est cherché dans les noms alternatifs du certificat ; OpenSSL 4 ignore son CN |

#### Bases de données
| Outil et arguments | Description |
|---|---|
| `exo42_mysql_query [url]` | Affiche toutes les lignes de la table MySQL `USER` |
| `exo43_mysql_dict [url]` | Affiche chaque ligne de la table `USER` comme un dictionnaire `colonne: valeur` |
| `exo44_mysql_insert [url]` | Insère « Serge » dans la table `USER`, valide, puis affiche les lignes |
| `exo45_postgres_connect [dsn]` | Vérifie la connexion à une base PostgreSQL |
| `exo46_postgres_create [dsn]` | Crée la table `eni_edition` et y insère une ligne, dans une transaction. Échoue si la table existe déjà |
| `exo47_postgres_transaction [dsn]` | Remplace le contenu de la table par une ligne, dans une transaction |
| `exo48_postgres_batch [dsn]` | Remplace le contenu de la table par quatre lignes, dans une transaction |
| `exo49_postgres_fetchall [dsn]` | Affiche toutes les lignes de la table |

`url` vaut `mysql://root:@127.0.0.1/python_db` par défaut, et `dsn` `"host=localhost user=postgres dbname=python_db"`. Dans `url`, `localhost` désigne toujours 127.0.0.1 : un serveur en IPv6 seul s'écrit `[::1]`. La base `python_db` et, pour MySQL, sa table `USER` (p. 73 du livre) doivent déjà exister. Les connexions ne sont pas chiffrées.

#### Travaux pratiques
| Outil et arguments | Description |
|---|---|
| `tp1_port_scanner <hôte>` | Teste 11 ports TCP courants sur toutes les adresses d'un hôte : ouvert, fermé, délai dépassé ou injoignable |
| `tp2_mailer` | Pose ses questions, puis envoie un message simple, une page HTML lue dans un fichier, ou une page HTML avec une pièce jointe |
| `tp3_ftp_fuzzer <serveur[:port]>` | Se connecte avec le compte ftp/ftp, envoie MKD, CWD et STOR suivis de 20 à 2000 « A », par pas de 20, et annonce la dernière charge envoyée avant le premier plantage |
| `tp4_subdomain_parser <url>` | Liste les sous-domaines du domaine de l'URL (`www.icq.com` donne `icq.com`) cités dans une page, sauf `www` |
| `tp5_mysql_bruteforce <serveur[:port]> <dictionnaire> [rapport]` | Essaie chaque mot d'un dictionnaire comme mot de passe root d'un serveur MySQL, sans chiffrement. `localhost` y désigne aussi 127.0.0.1. Un mot de plus de 213 octets est signalé, mais pas essayé |

### Chapitre 2 - Scapy (pnet)

| Outil et arguments | Description |
|---|---|
| `exo01_icmp_send <hôte>` | Envoie un echo request ICMP en IPv4, sans attendre la réponse |
| `exo02_covert_channel <interface> <ip source>` | Affiche le message qu'une machine cache dans l'identifiant IP de ses paquets ICMP, jusqu'au paquet de TTL supérieur à 230. Un paquet dont l'identifiant dépasse 255 est ignoré, même celui de fin |
| `exo03_ip_spoof <interface> <ip usurpée> <ip cible> <port> <mac>` | Envoie un paquet TCP SYN avec une adresse source usurpée. `mac` est celle de la cible, ou celle du routeur si la cible est sur un autre réseau |
| `exo04_rogue_ap_detect <interface> [délai_s]` | Demande une adresse en DHCP et affiche l'adresse MAC et IP de chaque serveur qui répond dans le délai (10 s par défaut). Un serveur inconnu trahit un routeur ou un point d'accès indésirable ; un point d'accès qui ne distribue pas d'adresses n'est pas détecté |
| `exo05_ipv6_neighbor_spoof <interface> <mac_cible> <ipv6_usurpée> <ipv6_cible> <mac_annoncée> [intervalle_s]` | Annonce à une machine, toutes les 5 s par défaut, une fausse adresse MAC pour l'adresse IPv6 d'une autre machine (Neighbor Advertisement). Comme dans le livre, l'annonce dit que cette adresse n'est pas un routeur : usurper le routeur peut couper la route par défaut de la cible au lieu de détourner son trafic |

> Nécessite les privilèges root/CAP_NET_RAW. Utilise la crate `pnet` (équivalent de Scapy). Sous Windows, `pnet` demande Npcap et son SDK (`Packet.lib`) pour compiler.

### Chapitre 3 - Débogage Windows (Win32 Debug API)

| Outil et arguments | Description |
|---|---|
| `win_debugger create <commande> [point d'arrêt]...` | Lance un programme, affiche ses threads et leurs registres, suit ses événements et ses exceptions |
| `win_debugger attach <pid> [point d'arrêt]...` | Fait de même avec un processus existant ; Entrée ou Ctrl+C le détache sans le tuer |

Un point d'arrêt est retiré dès qu'il est atteint ; avec `mem`, chaque page de la zone provoque un arrêt. Il s'écrit sous l'une de ces formes :

```text
bp <adresse>                    logiciel
hw <adresse> 1 x                matériel, à l'exécution
hw <adresse> <1|2|4> <w|rw>     matériel, en écriture ou en accès
mem <adresse> <taille>          mémoire, à la page de 4 Kio près
```

`<adresse>` vaut `<dll>!<fonction>`, par exemple `msvcrt.dll!printf`, ou `0x<hexadécimal>`.

> Windows uniquement. Ailleurs, l'outil compile et affiche un message. Les points d'arrêt demandent une cible 64 bits ; pour une cible 32 bits, les registres affichés peuvent être faux. Utilise la crate `windows`. Testé sous Wine, pas sous un vrai Windows.

### Chapitre 4 - Fuzzing

| Outil et arguments | Description |
|---|---|
| `exo01_ftp_connect_test <hôte[:port]> <user> <pass>` | Teste la connexion à un serveur FTP et affiche chaque réponse |
| `exo02_ftp_command_test <hôte[:port]> <user> <pass>` | Fait de même et envoie la commande PWD |
| `exo03_ftp_fuzzer <hôte[:port]> [user] [pass]` | Envoie MKD, CWD et STOR suivis de 10 à 2000 « A », par pas de 10, et annonce la dernière charge envoyée avant chaque plantage ; compte ftp/ftp par défaut |
| `exo04_file_fuzzer -e <exécutable> -x <extension> [itérations]` | Altère un fichier pris au hasard dans `examples`, l'ouvre avec l'application, l'arrête au bout de 4 s et enregistre chaque plantage dans `crashes` (Windows uniquement, testé sous Wine) |
| `exo05_http_fuzzer <hôte[:port]> [premier_cas]` | Envoie à un serveur HTTP (port 80 par défaut) les 58 596 cas que Sulley tire des cinq définitions du livre : verbes, verbes simples, POST, en-têtes et cookies. Affiche une ligne par cas et, si le serveur tombe ou se fige, le cas en cause et celui où reprendre |
| `exo06_ftp_fuzzer <hôte[:port]> [user] [pass] [premier_cas] [commande]...` | Fait de même en FTP avec les 1217 cas du livre, sur USER, PASS puis STOR, ou d'autres commandes comme MKD et CWD ; port 21 et compte ftp/ftp par défaut |

### Chapitre 5 - Traitement d'images (PIL)

| Outil et arguments | Description |
|---|---|
| `script01_image_info <image>` | Affiche le format, la taille et le type de pixels d'une image (après décodage, sauf pour TIFF, PNM et certains TGA), puis l'ouvre dans la visionneuse du système (`xdg-open`) |
| `script02_convert_jpeg <image>...` | Convertit chaque image en JPEG, dans un fichier `.jpg` du même nom, remplacé s'il existe. Un fichier déjà nommé `.jpg` est ignoré |
| `script03_thumbnail <image>...` | Crée pour chaque image une miniature JPEG de 128x128 au plus, nommée `<nom>.thumbnail` et remplacée si elle existe |
| `script04_identify_images <image>...` | Identifie des images par leur contenu : format, taille et type de pixels (après décodage, sauf pour TIFF, PNM et certains TGA). Signale les fichiers non reconnus |
| `script05_captcha_gen [sortie] [police.ttf]` | Génère un captcha de 6 caractères au hasard (`captcha.png` et `/usr/share/fonts/TTF/DejaVuSans-Bold.ttf` par défaut) |

> Utilise la crate `image`, qui lit les formats courants, mais moins que PIL/Pillow.

### Chapitre 6 - Forensic

#### Cryptographie
| Outil et arguments | Description |
|---|---|
| `script01_rot13_scanner [dossier]` | Repère les fichiers dont le nom contient `.txt` (`note.txt.bak` compris) et dont plus de la moitié des mots, une fois décodés en ROT13, figurent dans le fichier `dictionnaire` du dossier courant |
| `script02_rot13_encode [texte]` | Chiffre ou déchiffre un texte en ROT13 |
| `script03_base64_decode` | Décode une ligne de Base64 lue sur l'entrée standard |
| `script04_base64_file` | Encode puis décode en Base64 le texte fixe « Editions ENI », en écrasant `out.txt`, `out.b64` et `out_decoded.txt` |
| `script05_base64_gif <image.gif>` | Encode une image GIF en Base64 |
| `script06_des_bruteforce <chiffré en base64>` | Essaie sur un message chiffré en DES (ECB) les clés du fichier `keys.txt` du dossier courant (les 8 premiers octets de chaque ligne, tels quels), et affiche les résultats faits à plus de 90 % de lettres sans accent, de chiffres et de blancs |
| `script07_hash_scanner <dossier>` | Demande à hash.cymru.com si l'empreinte MD5 de chaque fichier est celle d'un logiciel malveillant. **Les empreintes sont envoyées en clair à ce service tiers** |
| `script08_md5_hash [texte]` | Calcule l'empreinte MD5 d'un texte |

#### Métadonnées
| Outil et arguments | Description |
|---|---|
| `script09_mp3_metadata <fichier.mp3>` | Affiche l'artiste, l'album, le titre et l'année d'un MP3 (ID3v2, sinon ID3v1) |
| `script10_exif_reader <image>` | Affiche les champs EXIF d'une image JPEG, TIFF, PNG ou WebP |
| `script11_pdf_metadata [dossier]` | Cherche, parmi les fichiers dont le nom contient `.pdf` en minuscules, ceux de plus de 5 pages dont l'auteur contient « ENI », et signale ceux qu'il n'a pas pu lire |
| `script20_photo_dates <dossier>` | Parcourt une arborescence et affiche, pour chaque fichier dont le nom contient `.jpg` ou `.jpeg`, la date de numérisation (EXIF) ou, à défaut, une autre de ses dates, avec le nom du champ. Signale les fichiers qu'il n'a pas pu lire |

#### Recherche et extraction
| Outil et arguments | Description |
|---|---|
| `script12_email_extractor <fichier>...` | Extrait les adresses email de fichiers texte ou binaires, sans doublon. Celles d'un contenu compressé (`.docx`, `.odt`, PDF) ou écrit en UTF-16 ne sont pas vues |
| `script13_pop3_search <serveur[:port]> <user> <pass> <mots.txt>` | Affiche les sujets d'une boîte POP3 sur TLS qui contiennent un des mots d'un fichier. Le certificat est vérifié ; un certificat autosigné se désigne par la variable `SSL_CERT_FILE` |
| `script16_file_walker [dossier] [motifs]...` | Liste les fichiers d'une arborescence dont le nom correspond à des motifs (`'*.py;*.htm;*.html'` par défaut) |
| `script17_zip_reader <archive.zip>` | Affiche le nom, la taille et le contenu de chaque fichier d'une archive, sans l'extraire sur le disque |
| `script18_zip_bruteforce <archive.zip> <dictionnaire>` | Cherche dans un dictionnaire le mot de passe d'une archive ZIP. L'essai porte sur la première entrée chiffrée et non vide |
| `script19_openoffice_reader [--xml] <document>...` | Extrait le texte, ou le XML brut, de documents OpenOffice et LibreOffice |

#### Applications (p. 242-243)
| Outil et arguments | Description |
|---|---|
| `exo01_shift_decrypt [texte]` | Décrypte un texte dont les minuscules sont décalées de deux lettres (par défaut, le texte de l'exercice du livre) |
| `exo02_ocr_rare_letters <fichier>` | Affiche les caractères qui n'apparaissent qu'une seule fois dans un fichier texte (ceux de `ocr.txt`, le fichier de l'exercice fourni avec l'outil, forment un mot) |
| `exo03_zip_chase <archive.zip> [index_depart]` | Suit les numéros d'un fichier à l'autre dans un zip et met bout à bout les commentaires des fichiers rencontrés (ceux de `channel.zip`, l'archive de l'exercice fournie avec l'outil, dessinent un mot) |
| `exo04_geoip_sniffer <interface> <GeoLite2-Country.mmdb>` | Affiche le code du pays source et du pays cible de chaque paquet IPv4 qui passe sur une interface, `??` pour une adresse sans pays dans la base. Nécessite root et une base [GeoLite2](https://dev.maxmind.com/geoip/geolite2-free-geolocation-data/), gratuite sur inscription |

#### Stéganographie
| Outil et arguments | Description |
|---|---|
| `script14_stegano_encode <image> <message> <sortie.png>` | Cache un message de 255 octets au plus dans les bits de poids faible du rouge d'une image |
| `script15_stegano_decode <image>` | Affiche le message caché par `script14_stegano_encode` |

## Scripts non portés

Deux des 17 exercices du livre n'ont pas d'outil : le hook SSL d'Internet Explorer (chapitre 3, p. 167) et la lecture de captcha (chapitre 5, p. 212). Manquent aussi :

- **Chapitre 1** : mode d'envoi en masse (« mail bombing ») du TP mailer et fichier de log demandé par son énoncé, `mail.sh`, extraits FTP (delete, rmd, mkd, rename), expressions régulières, BeautifulSoup (cellules de tableau), corps HTML (`chap1_exo29b.py`), XML, RSS et `fetchmany()`
- **Chapitre 2** : sessions interactives Scapy (construction de paquets, captures, traceroute, scans SYN, ACK, Xmas et IP, empoisonnement ARP, ping TCP d'un réseau, paquets malformés, IPv6), émetteur du canal caché, serveur d'essai de l'exercice IP spoofing
- **Chapitre 3** : scripts d'exemple du débogueur (`printf_random.py`, `buffer_overflow.py`, `boucle_printf.py`, violations d'accès), snapshots, traqueur de fonctions dangereuses
- **Chapitre 4** : fonction `fuzz()` de Scapy, reste de Sulley (entiers, tailles binaires, données binaires et aléatoires, valeurs ajoutées par fichier, encodages, dépendances, sommes de contrôle, legos, surveillance du réseau et du processus), envoi de courriel et détail des plantages (désassemblage, pile, SEH) du fuzzer de fichiers
- **Chapitre 5** : extraits PIL (découpe, rotation, filtres...), capture par webcam
- **Chapitre 6** : modification des étiquettes ID3, liste des trames ID3, macros VBA, lecture de documents Word, `oxygen.png`, module Volatility

## Compilation

```bash
# Compiler tout
cargo build --release

# Compiler un outil spécifique
cargo build --release -p tp1_port_scanner

# Exécuter un outil
cargo run -p tp1_port_scanner -- 192.168.1.1
```

Il faut Rust 1.89 ou plus récent et, sous Linux, les en-têtes d'OpenSSL et `pkg-config`. La compilation de l'ensemble n'a été vérifiée que sous Linux.

## Tests

```bash
# Tous les outils. Les ports 5555 (exo07 à exo09) et 1338 (exo10) doivent être libres :
# deux suites ne peuvent donc pas tourner en même temps
cargo test --workspace

# Outils Windows, depuis Linux avec mingw-w64 et Wine
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target x86_64-pc-windows-gnu -p win_debugger -p exo04_file_fuzzer

# Bases de données, sur un serveur jetable seulement : les tests créent et suppriment des bases et des comptes
MYSQL_URL=mysql://root:python@127.0.0.1 cargo test -p exo42_mysql_query -- --ignored
PG_DSN="host=127.0.0.1 user=postgres" cargo test -p exo47_postgres_transaction -- --ignored
```

## Licence

Ce projet est sous licence [GPL-3.0](LICENSE.md), sauf `ocr.txt` et `channel.zip`, tirés des fichiers complémentaires que les Éditions ENI distribuent avec le livre.
