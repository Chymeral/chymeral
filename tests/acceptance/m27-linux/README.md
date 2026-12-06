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

## Regenerar el kit

En Linux, sitúa los tres repositorios como directorios hermanos con las fuentes M27 de `current-dev`, incluidas las modificaciones locales. Instala las dependencias bloqueadas de Node con `npm ci` en `chymeral-node-sdk` si es necesario. Desde el host, con Rust, Node 22 o posterior, Python 3, Git y GNU binutils disponibles:

```sh
python3 tests/acceptance/m27-linux/build-kit.py target/m27-acceptance
```

El generador usa la arquitectura del sistema de compilación. Si el runtime de Node procede de una instalación de sistema, pasa `--node-license RUTA` con el archivo de licencia de esa distribución de Node. El archivo `BUILD.txt` del kit identifica las fuentes compiladas y la versión mínima de glibc de los ejecutables.
