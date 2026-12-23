# Hacking et Forensic - Développez vos propres outils en Rust

Port en Rust des outils Python du livre **"Hacking et Forensic - Développez vos propres outils en Python"** de Franck Ebel (Éditions ENI).

## Structure

Chaque outil est un binaire Rust indépendant dans un répertoire dédié.

### Chapitre 1 - Le réseau

#### Sockets
| Répertoire | Description |
|---|---|
| `exo01_socket_connect` | Création et connexion d'un socket TCP |
| `exo02_http_get` | Requête HTTP GET via socket |
| `exo03_http_get_loop` | HTTP GET avec boucle de réception |
| `exo04_socket_error_handling` | Socket avec gestion d'erreurs complète |
| `exo05_ftp_raw` | Client FTP brut via socket |
| `exo06_udp_client` | Client UDP |
| `exo07_tcp_server` | Serveur TCP (bind + listen) |
| `exo08_tcp_accept` | Serveur TCP acceptant des connexions |
| `exo09_chat_server` | Serveur de chat bidirectionnel |
| `exo10_reverse_shell` | Shell distant via socket |

#### DNS
| Répertoire | Description |
|---|---|
| `exo11_dns_lookup` | Résolution DNS |
| `exo12_dns_all_entries` | Résolution DNS listant toutes les entrées |
| `exo13_dns_tcp_only` | Résolution DNS filtrée TCP |
| `exo14_reverse_dns` | Résolution DNS inverse |
| `exo15_dns_query` | Requêtes DNS avec trust-dns |
| `exo16_dns_authoritative` | DNS depuis serveur autoritaire |
| `exo17_dns_formatted` | Résultats DNS formatés |

#### FTP
| Répertoire | Description |
|---|---|
| `exo18_ftp_connect` | Connexion FTP anonyme |
| `exo19_ftp_ascii_download` | Téléchargement FTP ASCII |
| `exo20_ftp_binary_download` | Téléchargement FTP binaire |
| `exo21_ftp_upload` | Upload FTP avec authentification |
| `exo22_ftp_nlst` | Listing FTP (nlst) |
| `exo23_ftp_dir` | Listing FTP (dir) |
| `exo24_ftp_recursive_download` | Téléchargement FTP récursif |

#### Web / HTTP
| Répertoire | Description |
|---|---|
| `exo25_web_source` | Récupération du source d'une page web |
| `exo26_http_get_params` | Construction d'URL avec paramètres GET |
| `exo27_http_post` | Requête HTTP POST |
| `exo28_http_auth` | Authentification HTTP Basic |

#### Parsing HTML
| Répertoire | Description |
|---|---|
| `exo29_html_title_parser` | Extraction du titre HTML |
| `exo30_html_entity_parser` | Parsing HTML avec entités |
| `exo31_html_charref_parser` | Extraction des liens HTML |

#### Email
| Répertoire | Description |
|---|---|
| `exo32_smtp_send` | Envoi d'email SMTP basique |
| `exo33_smtp_headers` | Email SMTP avec headers |
| `exo34_smtp_attachment` | Email avec pièce jointe |
| `exo35_email_analyzer` | Analyse d'un email (headers + corps) |
| `exo36_email_date` | Extraction de la date d'un email |
| `exo37_smtp_debug` | SMTP avec mode debug |
| `exo38_pop3_retrieve` | Récupération POP3 |
| `exo39_pop3_monitor` | Surveillance POP3 |

#### SSL
| Répertoire | Description |
|---|---|
| `exo40_ssl_connect` | Connexion SSL/TLS |
| `exo41_ssl_cert_verify` | Vérification de certificat SSL |

#### Bases de données
| Répertoire | Description |
|---|---|
| `exo42_mysql_query` | Requête MySQL (SELECT) |
| `exo43_mysql_dict` | MySQL avec résultats en dictionnaire |
| `exo44_mysql_insert` | Insertion MySQL |
| `exo45_postgres_connect` | Connexion PostgreSQL |
| `exo46_postgres_create` | Création de table PostgreSQL |
| `exo47_postgres_transaction` | Transaction PostgreSQL |
| `exo48_postgres_batch` | Insertion batch PostgreSQL |
| `exo49_postgres_fetchall` | Récupération complète PostgreSQL |

#### Travaux pratiques
| Répertoire | Description |
|---|---|
| `tp1_port_scanner` | Scanner de ports |
| `tp2_mailer` | Mailer (simple, HTML, pièce jointe) |
| `tp3_ftp_fuzzer` | Fuzzer FTP |
| `tp4_subdomain_parser` | Extracteur de sous-domaines |
| `tp5_mysql_bruteforce` | Brute force MySQL |

### Chapitre 2 - Scapy (pnet)

| Répertoire | Description |
|---|---|
| `exo01_icmp_send` | Envoi d'un paquet ICMP echo request |
| `exo02_covert_channel` | Canal caché via le champ IP ID des paquets ICMP |
| `exo03_ip_spoof` | IP spoofing - paquet TCP SYN avec IP source falsifiée |

> Nécessite les privilèges root/CAP_NET_RAW. Utilise la crate `pnet` (équivalent de Scapy).

### Chapitre 3 - Débogage Windows (Win32 Debug API)

| Répertoire | Description |
|---|---|
| `win_debugger` | Débogueur Windows complet (création de processus, attachement, énumération des threads, lecture des registres, breakpoints logiciels/matériels/mémoire, boucle d'événements de débogage) |

> Compilable sur toutes les plateformes mais fonctionnel uniquement sous Windows. Utilise la crate `windows`.

### Chapitre 4 - Fuzzing

| Répertoire | Description |
|---|---|
| `exo01_ftp_connect_test` | Test de connexion FTP (sockets bruts) |
| `exo02_ftp_command_test` | Test de commande FTP (PWD) |
| `exo03_ftp_fuzzer` | Fuzzer FTP - envoi de MKD/CWD/STOR avec payloads croissants |
| `exo04_file_fuzzer` | Fuzzer de format de fichier avec détection de crash (Windows uniquement) |

### Chapitre 5 - Traitement d'images (PIL)

| Répertoire | Description |
|---|---|
| `script01_image_info` | Affichage des informations d'une image |
| `script02_convert_jpeg` | Conversion de fichiers en JPEG |
| `script03_thumbnail` | Création de miniatures 128x128 |
| `script04_identify_images` | Identification d'images (format, taille, mode) |
| `script05_captcha_gen` | Génération de captcha |

> Utilise la crate `image` (équivalent de PIL/Pillow).

### Chapitre 6 - Forensic

#### Cryptographie
| Répertoire | Description |
|---|---|
| `script01_rot13_scanner` | Scanner ROT13 dans les fichiers |
| `script02_rot13_encode` | Encodeur/décodeur ROT13 |
| `script03_base64_decode` | Décodeur Base64 |
| `script04_base64_file` | Encodage/décodage Base64 de fichiers |
| `script05_base64_gif` | Encodage Base64 d'images GIF |
| `script06_des_bruteforce` | Brute force DES |
| `script07_hash_scanner` | Scanner de hash MD5 (hash.cymru.com) |
| `script08_md5_hash` | Générateur de hash MD5 |

#### Métadonnées
| Répertoire | Description |
|---|---|
| `script09_mp3_metadata` | Lecture des métadonnées MP3 (ID3) |
| `script10_exif_reader` | Lecture des données EXIF d'images |
| `script11_pdf_metadata` | Scanner de métadonnées PDF |

#### Recherche et extraction
| Répertoire | Description |
|---|---|
| `script12_email_extractor` | Extraction d'adresses email dans des fichiers |
| `script13_pop3_search` | Recherche par mots-clés dans une boîte POP3 |
| `script16_file_walker` | Parcours d'arborescence de fichiers |
| `script17_zip_reader` | Lecture de fichiers ZIP |
| `script18_zip_bruteforce` | Brute force de mots de passe ZIP |
| `script19_openoffice_reader` | Extraction de texte OpenOffice/LibreOffice |

#### Stéganographie
| Répertoire | Description |
|---|---|
| `script14_stegano_encode` | Encodage stéganographique (LSB) |
| `script15_stegano_decode` | Décodage stéganographique (LSB) |

## Compilation

```bash
# Compiler tout
cargo build --release

# Compiler un outil spécifique
cargo build --release -p tp1_port_scanner

# Exécuter un outil
cargo run -p tp1_port_scanner -- 192.168.1.1
```

## Licence

Ce projet est sous licence [GPL-3.0](LICENSE.md).
