# Kolibri

Reproductor MP3 local para terminal con interfaz moderna escrita en **Rust** (`ratatui` + `crossterm` + `rodio`/`symphonia-mp3` + `lofty`).

Diseñado para trabajar exclusivamente sobre una **carpeta raíz vinculada**: cada subcarpeta dentro de ella funciona automáticamente como una playlist, sin escanear el resto del sistema.

## Características

- **100% local**: sin servicios externos ni escaneo fuera de tu carpeta raíz de música.
- **Playlists por carpetas**: navega entre *"Todas las canciones"* y tus subcarpetas dentro de la raíz, o crea nuevas playlists (`N`) desde la propia app.
- **Solo MP3 + Metadatos ID3**: lectura rápida de título, artista, álbum y duración con `lofty`, y decodificación con `rodio` (`symphonia-mp3`) en un hilo dedicado vía `crossbeam-channel`.
- **Controles modernos**: barra de progreso en tiempo real, *seek* (±5s o clic en la barra), volumen, modos **Shuffle** y **Repeat** (`Off`, `All`, `One`), búsqueda rápida (`/`) y soporte de ratón.
- **Configuración persistente**: guarda tu carpeta raíz, volumen, última playlist y modos en `~/.config/kolibri/config.toml`.

## Compilación e instalación

```bash
# Ejecutar en modo desarrollo
cargo run

# Vincular una carpeta raíz directamente al arrancar
cargo run -- --root ~/Música

# Compilar binario optimizado (release)
cargo build --release

# O instalarlo en ~/.cargo/bin
cargo install --path .
```

## Atajos de teclado

| Tecla | Acción |
| :--- | :--- |
| `Tab` / `←` `→` / `h` `l` | Cambiar foco entre **Playlists** y **Canciones** |
| `↑` `↓` / `j` `k` | Mover selección |
| `Enter` | Abrir playlist o reproducir canción seleccionada |
| `Espacio` | Pausar / Reanudar |
| `x` | Detener reproducción |
| `n` / `p` | Siguiente / Anterior canción |
| `,` `.` / `Shift+←` `Shift+→` | Retroceder / Adelantar 5 segundos |
| `+` / `-` | Subir / Bajar volumen |
| `s` / `r` | Alternar Shuffle / Cambiar modo Repeat |
| `/` | Buscar en la playlist (`Esc` limpia el filtro) |
| `N` | Crear nueva carpeta/playlist dentro de la raíz |
| `o` | Vincular o cambiar carpeta raíz |
| `R` / `F5` | Recargar biblioteca |
| `?` / `F1` | Mostrar ayuda de atajos |
| `q` / `Ctrl+C` | Salir |
