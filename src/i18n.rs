//! UI localization (English default, Polish optional).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Pl,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pl => "pl",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Lang::En),
            "pl" => Some(Lang::Pl),
            _ => None,
        }
    }
}

pub struct Texts {
    // Status & common
    pub disconnected: &'static str,
    pub connected: &'static str,
    pub disconnect: &'static str,
    pub settings: &'static str,
    pub close: &'static str,
    pub cancel: &'static str,
    pub delete: &'static str,
    pub edit: &'static str,

    // Login screen
    pub saved_accounts: &'static str,
    pub no_saved_accounts: &'static str,
    pub new_credentials: &'static str,
    pub edit_account: &'static str,
    pub no_saved_password: &'static str,
    pub name: &'static str,
    pub host: &'static str,
    pub port: &'static str,
    pub user: &'static str,
    pub password: &'static str,
    pub save_account: &'static str,
    pub back: &'static str,
    pub connect: &'static str,

    // Tabs
    pub close_tab: &'static str,
    pub tab_terminal: &'static str,
    pub tab_browser: &'static str,
    pub tab_utilities: &'static str,
    pub no_tabs_hint: &'static str,

    // Utilities & Docker
    pub utilities_heading: &'static str,
    pub docker_containers: &'static str,
    pub docker_desc: &'static str,
    pub docker_show_stopped: &'static str,
    pub docker_loading: &'static str,
    pub docker_empty: &'static str,
    pub docker_col_name: &'static str,
    pub docker_col_status: &'static str,
    pub docker_col_ports: &'static str,
    pub docker_col_image: &'static str,
    pub docker_col_id: &'static str,

    // Browser
    pub folder_up: &'static str,
    pub refresh: &'static str,
    pub new_file: &'static str,
    pub file_name: &'static str,
    pub new_folder: &'static str,
    pub folder_name: &'static str,
    pub create: &'static str,
    pub upload_files: &'static str,
    pub open_terminal_here: &'static str,
    pub download: &'static str,
    pub properties: &'static str,
    pub empty_drop_hint: &'static str,
    pub choose_dest_folder: &'static str,
    pub drop_to_upload_prefix: &'static str,

    // Properties dialog
    pub prop_name: &'static str,
    pub prop_type: &'static str,
    pub prop_folder: &'static str,
    pub prop_file: &'static str,
    pub prop_path: &'static str,
    pub prop_calculating: &'static str,
    pub prop_size: &'static str,
    pub prop_size_err: &'static str,

    // Delete confirmation
    pub confirm_delete: &'static str,
    pub delete_folder_q: &'static str,
    pub delete_file_q: &'static str,

    // Editor picker & settings
    pub choose_editor: &'static str,
    pub choose_editor_desc: &'static str,
    pub connect_to_check: &'static str,
    pub checking: &'static str,
    pub available: &'static str,
    pub unavailable: &'static str,
    pub settings_language: &'static str,
    pub settings_editor: &'static str,
    pub ask_next_edit: &'static str,
    pub recheck: &'static str,

    // Backend status/errors
    pub bk_connecting: &'static str,
    pub bk_connect_failed: &'static str,
    pub bk_not_connected: &'static str,
    pub bk_load_dir_failed: &'static str,
    pub bk_delete_err: &'static str,
    pub bk_uploading: &'static str,
    pub bk_upload_err: &'static str,
    pub bk_upload_done: &'static str,
    pub bk_downloading: &'static str,
    pub bk_saved: &'static str,
    pub bk_download_err: &'static str,
    pub bk_editor_err: &'static str,
    pub bk_terminal_err: &'static str,
}

const EN: Texts = Texts {
    disconnected: "Disconnected",
    connected: "Connected",
    disconnect: "Disconnect",
    settings: "Settings",
    close: "Close",
    cancel: "Cancel",
    delete: "Delete",
    edit: "Edit",

    saved_accounts: "Saved accounts",
    no_saved_accounts: "No saved accounts.",
    new_credentials: "New credentials",
    edit_account: "Edit account",
    no_saved_password: "No saved password — enter it and connect",
    name: "Name:",
    host: "Host:",
    port: "Port:",
    user: "User:",
    password: "Password:",
    save_account: "Save account",
    back: "Back",
    connect: "Connect",

    close_tab: "Close tab",
    tab_terminal: "Terminal",
    tab_browser: "File browser",
    tab_utilities: "Utilities",
    no_tabs_hint: "No open tabs — click \"+\" at the top to open a terminal or file browser.",

    utilities_heading: "Utilities",
    docker_containers: "Docker containers",
    docker_desc: "List containers running on the server with names, ports and status.",
    docker_show_stopped: "Show stopped",
    docker_loading: "Loading containers...",
    docker_empty: "No containers found.",
    docker_col_name: "Name",
    docker_col_status: "Status",
    docker_col_ports: "Ports",
    docker_col_image: "Image",
    docker_col_id: "ID",

    folder_up: "Up",
    refresh: "Refresh",
    new_file: "New file",
    file_name: "File name:",
    new_folder: "New folder",
    folder_name: "Folder name:",
    create: "Create",
    upload_files: "Upload files…",
    open_terminal_here: "Open terminal here",
    download: "Download",
    properties: "Properties",
    empty_drop_hint: "(empty) — drag files here to upload",
    choose_dest_folder: "Choose destination folder",
    drop_to_upload_prefix: "Drop to upload to",

    prop_name: "Name",
    prop_type: "Type",
    prop_folder: "folder",
    prop_file: "file",
    prop_path: "Path",
    prop_calculating: "Calculating size...",
    prop_size: "Size",
    prop_size_err: "Size: error",

    confirm_delete: "Confirm delete",
    delete_folder_q: "Delete folder \"{name}\" and all its contents?",
    delete_file_q: "Delete file \"{name}\"?",

    choose_editor: "Choose text editor",
    choose_editor_desc: "Choose the editor to run on the server. Your choice will be saved (change in Settings).",
    connect_to_check: "(connect to check)",
    checking: "(checking...)",
    available: "available",
    unavailable: "unavailable",
    settings_language: "Language",
    settings_editor: "Text editor on server",
    ask_next_edit: "Ask on next edit",
    recheck: "Re-check",

    bk_connecting: "Connecting to",
    bk_connect_failed: "Connection failed",
    bk_not_connected: "Not connected",
    bk_load_dir_failed: "Cannot load",
    bk_delete_err: "Delete",
    bk_uploading: "Uploading",
    bk_upload_err: "Upload",
    bk_upload_done: "Upload finished",
    bk_downloading: "Downloading",
    bk_saved: "Saved",
    bk_download_err: "Download",
    bk_editor_err: "Cannot launch editor",
    bk_terminal_err: "Cannot launch terminal",
};

const PL: Texts = Texts {
    disconnected: "Rozłączono",
    connected: "Połączono",
    disconnect: "Rozłącz",
    settings: "Ustawienia",
    close: "Zamknij",
    cancel: "Anuluj",
    delete: "Usuń",
    edit: "Edytuj",

    saved_accounts: "Zapisane konta",
    no_saved_accounts: "Brak zapisanych kont.",
    new_credentials: "Nowe dane logowania",
    edit_account: "Edytuj konto",
    no_saved_password: "Brak zapisanego hasła – wpisz je i połącz",
    name: "Nazwa:",
    host: "Host:",
    port: "Port:",
    user: "Użytkownik:",
    password: "Hasło:",
    save_account: "Zapisz konto",
    back: "Wstecz",
    connect: "Połącz",

    close_tab: "Zamknij zakładkę",
    tab_terminal: "Terminal",
    tab_browser: "Przeglądarka plików",
    tab_utilities: "Narzędzia",
    no_tabs_hint: "Brak otwartych zakładek — kliknij „+” u góry, aby otworzyć terminal lub przeglądarkę plików.",

    utilities_heading: "Narzędzia",
    docker_containers: "Kontenery Docker",
    docker_desc: "Lista kontenerów uruchomionych na serwerze z nazwami, portami i statusem.",
    docker_show_stopped: "Pokaż zatrzymane",
    docker_loading: "Ładowanie kontenerów...",
    docker_empty: "Brak kontenerów.",
    docker_col_name: "Nazwa",
    docker_col_status: "Status",
    docker_col_ports: "Porty",
    docker_col_image: "Obraz",
    docker_col_id: "ID",

    folder_up: "Folder wyżej",
    refresh: "Odśwież",
    new_file: "Nowy plik",
    file_name: "Nazwa pliku:",
    new_folder: "Nowy folder",
    folder_name: "Nazwa folderu:",
    create: "Utwórz",
    upload_files: "Wyślij pliki…",
    open_terminal_here: "Otwórz terminal tutaj",
    download: "Pobierz",
    properties: "Właściwości",
    empty_drop_hint: "(pusto) – przeciągnij tutaj pliki, aby je wysłać",
    choose_dest_folder: "Wybierz folder docelowy",
    drop_to_upload_prefix: "Upuść, aby wysłać do",

    prop_name: "Nazwa",
    prop_type: "Typ",
    prop_folder: "folder",
    prop_file: "plik",
    prop_path: "Ścieżka",
    prop_calculating: "Obliczanie rozmiaru...",
    prop_size: "Rozmiar",
    prop_size_err: "Rozmiar: błąd",

    confirm_delete: "Potwierdź usunięcie",
    delete_folder_q: "Usunąć folder \"{name}\" wraz z całą zawartością?",
    delete_file_q: "Usunąć plik \"{name}\"?",

    choose_editor: "Wybierz edytor tekstu",
    choose_editor_desc: "Wybierz edytor uruchamiany na serwerze. Wybór zostanie zapisany (zmiana w Ustawieniach).",
    connect_to_check: "(połącz, aby sprawdzić)",
    checking: "(sprawdzanie...)",
    available: "dostępny",
    unavailable: "niedostępny",
    settings_language: "Język",
    settings_editor: "Edytor tekstu na serwerze",
    ask_next_edit: "Pytaj przy następnej edycji",
    recheck: "Sprawdź ponownie",

    bk_connecting: "Łączenie z",
    bk_connect_failed: "Połączenie nieudane",
    bk_not_connected: "Brak połączenia",
    bk_load_dir_failed: "Nie można wczytać",
    bk_delete_err: "Usuwanie",
    bk_uploading: "Wysyłanie",
    bk_upload_err: "Upload",
    bk_upload_done: "Wysyłanie zakończone",
    bk_downloading: "Pobieranie",
    bk_saved: "Zapisano",
    bk_download_err: "Download",
    bk_editor_err: "Nie można uruchomić edytora",
    bk_terminal_err: "Nie można uruchomić terminala",
};

pub fn tr(lang: Lang) -> &'static Texts {
    match lang {
        Lang::En => &EN,
        Lang::Pl => &PL,
    }
}
