# Seguridad, privacidad y conservación del trabajo

[Guía principal](../../agents-instructions.md) · [Contratos IPC](ipc.md) · [Pruebas](../ingenieria/pruebas.md)

## Fronteras de confianza

| Entrada                                           | Riesgo                                              | Medida                                                                                    |
| ------------------------------------------------- | --------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| Repositorio recibido de terceros                  | Configuración y hooks capaces de ejecutar programas | Verificar confianza antes de invocar Git en esa ubicación                                 |
| Texto de commits, archivos, referencias y errores | HTML, secuencias de control o enlaces engañosos     | Renderizar como texto y hacer visibles caracteres ambiguos en acciones sensibles          |
| Petición de la WebView                            | Operación fuera de alcance                          | Autorizar sesión y ventana, validar entradas y comprobar estado en Rust                   |
| Ruta o enlace simbólico                           | Acceso fuera del directorio autorizado              | Validar el destino real y limitar la lectura al objeto previsto                           |
| Remoto o asistente de credenciales                | Filtración de secretos o ejecución externa          | Limitar protocolos, ocultar credenciales y respetar el mecanismo de autenticación elegido |

## Apertura y ejecución

- Antes de abrir por primera vez una carpeta, identificar la ubicación real y explicar que su configuración de Git puede ejecutar herramientas externas. Si la procedencia es dudosa, no ejecutar Git dentro de ella. Permitir cancelar o elegir otra carpeta. La propiedad de archivos por sí sola no establece confianza. Ver [consideraciones de seguridad de Git](https://git-scm.com/docs/git#_security).
- No desactivar las comprobaciones de propiedad ni añadir excepciones globales a `safe.directory`. Si la raíz o los metadatos apuntan a otra ubicación, comprobar el nuevo alcance. Para carpetas recordadas, volver a validar su identidad y omitir el diálogo de confianza solo si coinciden la raíz y los directorios Git que el usuario ya aprobó. Si cambia cualquiera, volver a pedir confianza.
- Usar un ejecutable resuelto desde una ubicación de confianza y argumentos separados, sin interpolación en una shell. Controlar directorio de trabajo y variables heredadas que redirigen Git, el índice o la configuración. No tomar el ejecutable del repositorio abierto.
- Aceptar operaciones concretas. Validar referencias según su tipo, separar opciones y rutas con `--` cuando corresponda y usar rutas literales en comandos compatibles, por ejemplo `git --literal-pathspecs add -- <ruta>`. Un separador por sí solo no deshabilita patrones.
- En vistas de lectura, evitar paginadores, diffs externos y conversiones de texto. Impedir descargas implícitas en clones parciales cuando se trabaja sin red. Si no se puede garantizar una lectura local, explicarlo antes de solicitar el objeto.
- En escrituras de confianza, respetar hooks, firma y configuración del usuario. No saltar verificaciones al reintentar. Manejar peticiones de interacción sin dejarlas bloqueadas en una consola invisible.
- Activar por defecto el recuerdo de repositorios. Guardar raíces, ubicaciones de metadatos y la aprobación de confianza asociada a cada alcance en los datos privados de la aplicación. No guardar diffs, mensajes ni credenciales. Revalidar el alcance antes de abrir un reciente y pedir confianza una sola vez mientras coincidan la raíz y los directorios Git. Al quitar una ubicación, borrar la lista o desactivar el recuerdo desde Configuración, borrar también las aprobaciones asociadas.
- Guardar la identidad global de GitKraft en las preferencias privadas de la aplicación y aplicarla solo al proceso de commit mediante opciones de configuración de ese proceso. No modificar `.git/config` ni la configuración global de Git. Excluir identidad y mensaje de commit de los registros.

## Tauri y WebView

Utilizar capacidades mínimas por ventana y restringir de forma explícita los comandos propios mediante el manifiesto y los permisos correspondientes. Los comandos registrados en la aplicación están disponibles por defecto para sus ventanas. Revisar los permisos efectivos cuando se solapan capacidades. Ver [capacidades de Tauri 2](https://v2.tauri.app/security/capabilities/).

Configurar una [política de seguridad de contenido](https://v2.tauri.app/security/csp/) para recursos locales y el transporte necesario de Tauri. Separar desarrollo y producción. Evitar contenido remoto privilegiado, navegación arbitraria, `v-html` con datos del repositorio y permisos genéricos de shell o sistema de archivos. Abrir enlaces externos únicamente por una acción explícita y con esquemas permitidos.

## Confirmación proporcional al riesgo

| Nivel                           | Ejemplo                                                                                                                                  | Interacción                                                                           |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| Consulta local                  | Historial o diff                                                                                                                         | Acceso directo en un repositorio de confianza                                         |
| Edición habitual                | Preparar o retirar sin cambios simultáneos en ambos lados                                                                                | Acción explícita, resultado visible y forma de corregirlo                             |
| Escritura con alcance revisable | Commit, cambio de rama o push normal                                                                                                     | Resumen de contenido, destino y acción inequívoca                                     |
| Pérdida o reescritura posible   | Sustituir una versión intermedia del índice, descartar, eliminar referencias, enmendar, abortar, reset destructivo o publicación forzada | Vista previa, advertencia de pérdida, confirmación específica y opción segura inicial |

Vincular la confirmación a la selección exacta y al estado revisado. Si cambian, invalidarla. Informar de lo que Git puede recuperar y de los cambios locales cuya pérdida puede ser definitiva.

## Red y privacidad

- Preferir los mecanismos de credenciales de Git y el agente SSH existentes. No almacenar tokens, contraseñas ni claves privadas en preferencias, almacenamiento web, argumentos visibles o registros. No desactivar la validación de certificados ni de identidad del servidor.
- Verificar el destino efectivo de envío y obtención. Admitir inicialmente HTTPS y SSH, y rutas locales elegidas explícitamente. Rechazar transportes externos desconocidos y evitar la inicialización recursiva automática de submódulos.
- Mantener desactivadas por defecto la telemetría y las consultas remotas periódicas. Limitar los registros a código de evento, duración, contadores y resultado. Permitir borrar los recientes. Excluir diffs, mensajes de commit, rutas, URLs con secretos y salida cruda de procesos de informes de diagnóstico.
