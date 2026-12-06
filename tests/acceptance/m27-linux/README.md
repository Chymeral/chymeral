# Aceptación de M27 en un escritorio Linux

El kit contiene el host, la sonda Rust y el ejemplo Node con su runtime. Se construye con los cambios locales de las tres ramas `current-dev`. Para el kit x86_64 preparado en Ubuntu 24.04 se requiere glibc 2.39 o posterior, las bibliotecas habituales de C y C++, una sesión Wayland o X11 y un controlador gráfico compatible con el host. Puedes comprobar la arquitectura con `uname -m` y la versión de glibc con `getconf GNU_LIBC_VERSION`.

## Ejecutar en el equipo Linux

1. Copia el archivo `m27-linux-x86_64.tar.gz` y su archivo `.sha256` a una misma carpeta. Desde una terminal de tu sesión gráfica local, entra en esa carpeta y ejecuta estos comandos como tu usuario:

   ```sh
   sha256sum -c m27-linux-x86_64.tar.gz.sha256
   tar -xzf m27-linux-x86_64.tar.gz
   cd m27-linux-x86_64
   ./run.sh
   ```

2. En la ventana de Rust, localiza el anillo turquesa y la curva ámbar sobre el rectángulo oscuro. **Deja el equipo quieto hasta el aviso «Puedes hacer los clics»** en la terminal (unos seis segundos después de aparecer ambas figuras). Con el botón principal, haz clic en el centro del hueco y después en la banda turquesa. El anillo debe moverse a la derecha, volverse coral y mostrar un hueco más pequeño. La curva debe bajar, volverse azul y ensancharse. Haz clic en el centro del trazo azul para cerrar la ventana y confirma en la terminal lo que viste.

3. El medidor admite clics adicionales en el fondo y reconoce la pulsación en el anillo por el evento que recibió el cliente. La comprobación visual exige pulsar el hueco antes de actualizar el anillo. Se abrirán y cerrarán dos ventanas automáticas para comprobar el solapamiento y los estilos del trazo. Repite la secuencia cuando aparezca la ventana interactiva de Node. Si una etapa queda incompleta, el lanzador continúa con las demás y conserva el fallo en el resultado global. Tras completar todas las etapas, confirma en la terminal si utilizaste el escritorio local del equipo.

4. Devuelve el archivo `.tar.gz` cuya ruta imprime el programa. Incluye el resultado por SDK, los registros del cliente y del host, la identificación de la compilación y el backend gráfico. En una ejecución satisfactoria en el equipo verás `Resultado: NATIVA OK`. Si falla una etapa, devuelve su informe e indica qué se veía al fallar. Puedes repetir la prueba con `./run.sh`; cada ejecución crea su propio informe.

Para repetir solo la etapa visual de Rust en el VAIO, ejecuta `./run.sh --rust-visual` en la carpeta extraída. Espera el aviso de reposo, pulsa hueco, banda y curva, y confirma lo observado. El informe identifica el alcance con `Resultado: NATIVA OK (rust / visual)` si la etapa pasa. El medidor usa la hora de entrada de las pulsaciones que llegaron a un nodo de la escena; un clic en espacio vacío no altera la correspondencia con el cliente.

El lanzador selecciona Wayland o X11 según la sesión y utiliza la configuración predeterminada de Chymeral para esta prueba. Un ensayo en WSLg queda registrado como `ENSAYO_WSL`. La aceptación corresponde a la combinación de equipo, escritorio y backend que figura en el informe.

## Qué mide cada pasada

El host y la sonda Rust se compilan en modo optimizado (`release`). Con cada SDK se guarda un archivo `*-visual.metrics.json`. El registro del host identifica el adaptador, el controlador y la API gráfica que utilizó.

- **Arranque (ms)** desde la entrada en `main` del host hasta la primera llamada completada a `present` con el fondo, el anillo y la curva.
- **Reposo** tras un segundo de estabilización. Durante cinco segundos se toma una muestra por segundo, incluidos ambos extremos. Para cada proceso (host y cliente) se registra la CPU media en porcentaje de un núcleo y la media de memoria residente en MiB. Las muestras proceden de `/proc`; la RSS de cada proceso incluye sus páginas compartidas. GPU, compositor y consumo eléctrico quedan fuera de esta medición.
- **Respuesta (ms)** desde que el host recibe la pulsación en la banda hasta la llamada completada a `present` con las cuatro modificaciones del cliente, incluida la curva azul. Se usa el mismo reloj monotónico que para el arranque. El barrido físico del monitor ocurre fuera del punto de medida.

Cada ejecución aporta una observación por SDK. Para comparar versiones, conserva el mismo equipo, sesión gráfica, alimentación y kit de prueba, cambia solo la versión que quieres evaluar y repite varias pasadas. Guarda todos los informes antes de salir de la sesión Live.

## Comparar el clic secuencial con `scene_batch` en X11

En Manjaro Xfce, abre la carpeta del USB en una terminal y ejecuta
`bash probar-vaio.sh`. El lanzador verifica el archivo, extrae el kit en
un directorio temporal local y copia el informe comprimido a `resultados/`
en el USB. Requiere Python 3 y las bibliotecas del escritorio X11. Incluye
Node, los dos clientes, el host, xdotool y libxdo. En modo automático
deja libres el ratón y el teclado. Para una prueba manual corta, ejecuta
`bash probar-vaio.sh --manual --pairs 2`.

Por defecto se ejecutan 20 pares por SDK (80 ventanas). Cada ventana crea
la misma escena y recibe los clics en el hueco, la banda y la curva final.
El orden de los SDK y de las dos variantes alterna entre pares. La variante
original envía cuatro órdenes confirmadas. Con `--scene-batch`, el mismo clic
envía un lote con dos cambios, uno por trazado. El reloj monotónico del host
mide desde la entrada de la pulsación hasta el retorno de `present` de la
escena completa. El intervalo excluye el arranque y el barrido del monitor.

El archivo `comparacion.json` recoge todas las observaciones, el primer cambio,
el número de presentaciones observadas al actualizar, la mediana y el p95
por SDK y variante (rango más próximo superior para p95). Conserva los logs
del host y cliente con el JSON. En la carpeta extraída también se puede ejecutar
`python3 compare.py`. Para Windows pasa `--host`, `--rust`, `--node` y
`--js` con las rutas del host, del ejemplo Rust en release, del runtime Node
y del ejemplo Node empaquetado como ESM. Para crear el kit autónomo del VAIO en Ubuntu, añade `--bundle-xdotool` al comando de compilación. Esta opción busca `xdotool`,
`libxdo.so.3` y el aviso de licencia del paquete de Ubuntu.

### Resultados de latencia

El 6 de diciembre de 2026 se completaron 20 pares por SDK y entorno, con 240
pasadas en total. En cada par se midió el mismo gesto con cuatro órdenes
`set_node` confirmadas y con un `scene_batch` de dos operaciones. Los tiempos
van desde la pulsación en la banda hasta el retorno de `present` con el
anillo y la curva en su estado final. La reducción se calcula sobre las
medianas sin redondear. Con 20 observaciones, el p95 es el 19.º valor en
orden ascendente.

| Entorno y adaptador | SDK | Mediana secuencial (ms) | Mediana en lote (ms) | Reducción | p95 secuencial (ms) | p95 en lote (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| VAIO · Manjaro Xfce/X11 · Intel HD 3000, OpenGL | Rust | 76,4 | 29,7 | 61,1 % | 83,5 | 33,3 |
| VAIO · Manjaro Xfce/X11 · Intel HD 3000, OpenGL | Node | 72,9 | 29,5 | 59,5 % | 82,4 | 33,2 |
| Windows 11 · Radeon RX 6600, Vulkan | Rust | 57,2 | 28,7 | 49,8 % | 62,0 | 31,5 |
| Windows 11 · Radeon RX 6600, Vulkan | Node | 65,8 | 29,7 | 54,8 % | 73,3 | 41,5 |
| Ubuntu 24.04 en WSL 2 · X11/Xephyr · llvmpipe, Vulkan | Rust | 60,8 | 27,9 | 54,1 % | 63,4 | 33,0 |
| Ubuntu 24.04 en WSL 2 · X11/Xephyr · llvmpipe, Vulkan | Node | 58,0 | 26,4 | 54,5 % | 61,8 | 31,8 |

El lote terminó antes en los 120 pares. En el VAIO, el primer cambio de la
variante secuencial llegó en unos 28 ms de mediana con ambos SDK. La escena
completa requirió cuatro presentaciones en las 40 pasadas secuenciales. En
las 40 pasadas con lote, el primer fotograma actualizado ya contenía ambos
trazados en su estado final. La comparación de rendimiento corresponde a
cada entorno por separado. WSL utilizó renderizado por software.

Los informes originales se identifican como `m27-latencia-_2jzcthv` (VAIO),
`m27-latencia-g9afu5hs` (Windows) y `m27-latencia-vzhqw8v3` (WSL).

## Regenerar el kit

En Linux, sitúa los tres repositorios como directorios hermanos con las fuentes M27 de `current-dev`, incluidas las modificaciones locales. Instala las dependencias bloqueadas de Node con `npm ci` en `chymeral-node-sdk` si es necesario. Desde el host, con Rust, Node 22 o posterior, Python 3, Git y GNU binutils disponibles:

```sh
python3 tests/acceptance/m27-linux/build-kit.py target/m27-acceptance
```

El generador usa la arquitectura del sistema de compilación. Si el runtime de Node procede de una instalación de sistema, pasa `--node-license RUTA` con el archivo de licencia de esa distribución de Node. El archivo `BUILD.txt` del kit identifica las fuentes compiladas y la versión mínima de glibc de los ejecutables.

Para preparar el USB de la comparación, compila con `--bundle-xdotool` y copia
`m27-linux-x86_64.tar.gz`, su `.sha256` y el lanzador
`tests/acceptance/m27-linux/probar-vaio.sh` a la misma carpeta del pendrive.
