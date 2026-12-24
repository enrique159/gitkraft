# Estrategia de pruebas

[Guía principal](../../agents-instructions.md) · [Flujos](../producto/flujos.md) · [Rendimiento](rendimiento.md)

## Capas

| Nivel             | Comportamiento que debe comprobar                                                                                          |
| ----------------- | -------------------------------------------------------------------------------------------------------------------------- |
| Rust unitario     | Interpretación de bytes, argumentos literales, permisos, reglas de mutación y cálculo de carriles si se implementa en Rust |
| Rust con Git real | Contenido del índice, archivos, referencias y resultado de conflictos antes y después de cada operación                    |
| Contratos IPC     | Mismas muestras válidas y de error en Rust y TypeScript, campos opcionales, versiones y sesiones inválidas                 |
| Vue y componentes | Accesibilidad, interacción, estados vacíos, errores, virtualización y descarte de respuestas tardías                       |
| Escritorio        | Selector nativo, permisos reales, comunicación entre capas, atajos y ciclo de vida de procesos                             |
| Distribución      | Arranque e interacción desde el paquete instalado en cada sistema anunciado                                                |

Las pruebas montan Vue directamente con Vitest y jsdom. Esto evita depender de herramientas adicionales para simular la interfaz. Ejecutar `npm run check` para comprobar el proyecto. Las [pruebas de la interfaz](../../../src/App.test.ts) simulan el transporte. Las [pruebas Rust](../../../src-tauri/src/git.rs) verifican la salida de Git y las muestras IPC. Confirmar la herramienta de pruebas de escritorio según su cobertura real de cada plataforma. Registrar pruebas manuales cuando un recorrido nativo no esté automatizado.

Las [pruebas de inspección](../../../src-tauri/src/repository/tests.rs) construyen repositorios temporales para el estado inicial, los dos lados del índice, rutas literales, binarios sin seguimiento, worktrees, un conflicto real y el corte de página en un merge. Las pruebas de Vue cubren la selección por teclado, la respuesta tardía tras cambiar de repositorio y un error aislado del historial. El [grafo](../../../src/features/history/graph.test.ts) compara el cálculo por páginas con el recorrido completo.

H2 añade pruebas con Git real para inicializar una rama en una carpeta con archivos existentes, recordar recientes por defecto, persistir la identidad global de GitKraft, rechazar una vista previa obsoleta, retirar lo preparado conservando el disco, crear el primer commit, confirmar el índice de B mientras C permanece pendiente y conservar índice e identidad ante el rechazo de un hook. Vue comprueba la configuración global, la confirmación que muestra ambos diffs y que el borrador se mantiene ante un error. El usuario confirmó el recorrido en desarrollo con `npm run desktop`.

H3 amplía la búsqueda a todo el historial disponible en escritorio. La prueba de Vue cubre el atajo, una página de búsqueda sin coincidencias que conserva su cursor y el retorno con foco al grafo desde un resultado fuera de las filas cargadas. Las pruebas de Rust comprueban con Git real el intercambio entre dos clones, el envío de una sola etiqueta, el rechazo al intentar sustituir esa etiqueta, el rechazo por avance del remoto, la preservación del índice y los archivos y la comparación en ambos sentidos.

La comprobación del paquete de H1 en macOS arm64 con Git 2.47.1 pasó por Cmd + O, selección de una subcarpeta, confirmación de la raíz, revisión de preparados y pendientes con teclado, modo lado a lado, selección del segundo padre de un merge y cambio a un repositorio vacío. Se probaron los temas claro y oscuro. La ventana estrecha se comprobó después en H2. Quedan pendientes el recorrido asistido completo y las plataformas adicionales.

### Paquete de escritorio de H2

El 22 de diciembre de 2026 se generó `GitKraft.app` 0.1.0 desde la revisión `897dec8` con `npm run bundle -- --bundles app`. El paquete pesó 8,03 MiB, abrió en macOS 27.2.1 arm64 y detectó Git 2.47.1. Para probar escrituras se generó un segundo paquete de la misma revisión con un identificador de aplicación distinto y preferencias propias.

- Se inicializó `main` en una carpeta temporal con espacios y Unicode. Se conservó el archivo existente, se aplicó la identidad de prueba y el repositorio se pudo reabrir desde recientes tras confirmar la confianza.
- Se creó el primer commit con Cmd + Intro. Git confirmó que el commit contenía `A` y que `B` seguía en disco como cambio pendiente. Se probó también retirar `B` del índice y volver a prepararlo.
- Un hook `pre-commit` rechazó el siguiente commit. La interfaz mantuvo el borrador y mostró el error. Git confirmó que HEAD permaneció en el primer commit y que `B` seguía en el índice y en disco.
- Se revisaron los temas claro y oscuro, Tab y Mayús + Tab, el foco al salir de Configuración y el foco al volver del detalle al grafo con la ventana de 400 px de ancho.

La prueba fue local. El ejecutable tenía una firma ad hoc del enlazador y `codesign --verify --strict` no validó el paquete completo porque sus recursos no estaban sellados. La firma de distribución y la notarización quedan pendientes.

### Paquete de escritorio de H3

El 22 de diciembre de 2026 se generó GitKraft 0.1.0 en macOS 27.2.1 arm64 con Git 2.47.1. Se usó un identificador separado para conservar intactas las preferencias habituales. La prueba utilizó dos clones temporales y un remoto bare local.

- Desde el paquete, se clonó en una carpeta vacía tras revisar origen efectivo y destino, se publicó una rama tras revisar su commit saliente y se creó y publicó una etiqueta elegida. El segundo clon obtuvo el commit y la etiqueta e integró el commit por avance directo.
- Tras crear dos puntas distintas, el paquete mostró el rechazo al publicar. Obtener de nuevo mostró un commit por cada lado y deshabilitó la integración. La comparación listó los archivos de cada punta, mostró el diff e invirtió sus cambios al intercambiar base y destino. Git confirmó que las puntas no cambiaron tras el rechazo y que se conservaron las versiones preparada y pendiente de un archivo.
- Se revisaron los temas claro y oscuro, Tab en el diálogo de publicación y Cmd + F en el historial. «Ver en el grafo» enfocó el commit seleccionado. En la variante de 400 × 620 px se comprobó el acceso a Historial y Comparar revisiones, el foco del buscador y la lista de commits divergentes sin salir del diálogo.

El 23 de diciembre de 2026 se compiló la revisión `3587317` de GitKraft 0.1.0 en macOS 27.2.1 arm64 con Git 2.47.1. Se usó un identificador de aplicación separado. Las pruebas se hicieron desde **Clonar repositorio** en el paquete nativo contra un repositorio sintético servido por HTTPS y OpenSSH en la interfaz de bucle local.

| Caso | Resultado |
| --- | --- |
| HTTPS con acceso | Clon abierto en GitKraft y HEAD igual al commit del remoto. |
| HTTPS con acceso rechazado | El servidor devolvió HTTP 401. GitKraft mostró el diagnóstico de autenticación, dejó la carpeta vacía y permitió reintentar. |
| SSH con acceso | Clon abierto en GitKraft y HEAD igual al commit del remoto. |
| SSH con acceso rechazado | El servidor rechazó la clave del agente de prueba. GitKraft mostró el diagnóstico de autenticación, dejó la carpeta vacía y permitió reintentar. |

Se mantuvieron activas la validación del certificado TLS y la verificación de la identidad del servidor SSH. Se usaron un asistente de credenciales, un archivo de identidades conocidas y un agente SSH temporales. El primer intento HTTPS quedó esperando en el asistente del Llavero heredado de la configuración del sistema. Se canceló y se repitió con el asistente temporal como único asistente. Se comprobó que los archivos personales de SSH quedaron intactos y que no había una entrada del servidor de prueba en el Llavero. El alcance de esta matriz fue la clonación contra servidores controlados. La publicación y la obtención se verificaron en el recorrido anterior con remoto local.

### Selector rápido de ramas

Las pruebas de Vue comprueban la carga al desplegar, el filtro sin coincidencias, el rechazo de Git, el refresco después del cambio y la confirmación con cambios locales. En el paquete de macOS arm64, una ventana de 400 px mostró los últimos commits de tres ramas sintéticas. Se verificaron los temas claro y oscuro, el cambio de rama con flechas e Intro y el retorno del foco con Esc. La carga de metadatos se limita al selector abierto.

### H4 · Integración y recuperación

Las pruebas Rust con Git real preparan dos hunks separados y verifican stage, unstage y descarte parcial; un cambio externo invalida el parche y conserva índice y disco. La lectura por ventanas de un archivo grande no pierde ni repite bytes. El flujo de stash guarda staged y unstaged, excluye los archivos sin seguimiento por defecto, permite incluirlos explícitamente, restaura con `--index` y elimina solo tras otra revisión. También verifica merge divergente, bloqueo por cambios rastreados, rebase interrumpido, reapertura y continuación o aborto después de revisar. Cherry-pick y revert crean el commit esperado. Amend prueba archivos staged sin cambiar el mensaje y cambio de mensaje conservando lo que queda staged. Vue comprueba revisión antes de aplicar o descartar un hunk, confirmación del stash, restauración staged/unstaged por defecto y guardado de texto separado de marcar resuelto.

En la última ejecución automatizada: Vue 28/28 y Rust 31/31 pruebas ejecutables; quedan dos mediciones manuales ignoradas.

### H5 · Operaciones avanzadas

Rust usa repositorios Git temporales para verificar que una entrada del reflog se recupera en una rama nueva sin mover HEAD; soft, mixed y hard actualizan el destino esperado; el historial sigue un renombre; blame asigna líneas a sus commits; los worktrees aíslan archivos y bloquean la retirada cuando hay contenido local. Las preferencias conservan atajos tras recargar, rechazan combinaciones duplicadas y aceptan solo teclas soportadas. Vue comprueba captura, uso de un atajo personalizado y rechazo de un atajo repetido. La última ejecución pasó 28/28 pruebas de Vue y 31/31 pruebas Rust ejecutables.

La medición manual de release, con Git 2.47.1 en macOS arm64, usó 30 repeticiones calientes sobre 10 000 commits y 5 001 archivos. Mediana/p95: abrir sesión 18,1/18,7 ms; consultar estado 15,4/15,8 ms; primera página de 100 commits 45,9/48,7 ms; primera página de 100 commits por archivo 64,0/65,3 ms; blame de una línea 6,6/9,9 ms; reflog 15,1/15,5 ms; lista de un worktree 13,8/14,1 ms. Son tiempos del backend que incluyen subprocesos Git, sin transporte IPC ni renderizado. La muestra grande de 100 000 commits y 50 000 archivos no se completó en un tiempo razonable y no se considera verificada.

### Paquete de escritorio de H4

El 24 de diciembre de 2026 se generó GitKraft 0.1.0 con `npm run bundle -- --bundles app` para macOS arm64. La primera pasada encontró que Tauri rechazaba `get_conflict` por no estar declarado en la ACL. Se añadieron las órdenes de H4 a la generación de permisos de `src-tauri/build.rs` y a la capacidad `main`; después se reconstruyó el paquete y se repitieron los recorridos.

| Caso | Resultado |
| --- | --- |
| Conflicto de texto | Se editó y guardó la resolución, se marcó en el índice y se continuó el merge. La operación terminó y el repositorio quedó limpio. |
| Rebase interrumpido | Se cerró y reabrió la aplicación durante el conflicto. Se revisó el efecto del aborto y se confirmó; Git regresó a la rama original sin cambios locales. |
| Conflicto binario | Se eligió una versión completa, se marcó resuelta y se continuó. El archivo final coincidió con los bytes del lado elegido. |
| Fragmento obsoleto | Un cambio externo posterior a la vista previa fue rechazado; la interfaz actualizó el diff y conservó la modificación externa. |
| Operación con cambios previos | La integración fue bloqueada al revisar con cambios rastreados sin guardar; Git conservó esos cambios. |
| Teclado y temas | Se revisaron recuperación y conflictos binarios en temas claro y oscuro, con foco visible al navegar con Tab. |

Todos los recorridos se hicieron en repositorios sintéticos temporales desde el paquete nativo. La medición manual ignorada no formó parte de esta matriz.

### Paquete local de H5

El 24 de diciembre de 2026, en macOS arm64, se generaron `GitKraft.app` de 9,47 MiB y `GitKraft_0.1.0_aarch64.dmg` de 4,33 MiB desde el árbol de trabajo de H5. Tauri requirió ejecutar el empaquetado fuera del sandbox para iniciar FSEvents sobre `src-tauri/Cargo.toml`. Se abrió el `.app` generado, se confirmó el diagnóstico de Git y se revisaron los tres atajos predeterminados en Configuración. No se abrió el repositorio de desarrollo ni se cambió su estado.

El empaquetado usó `--no-sign`. La instalación desde el DMG, la firma, la notarización y las pruebas en un entorno limpio quedan pendientes; por eso H5 aún no declara una distribución estable.

## Repositorios de prueba

Crear una carpeta temporal por caso y construir el historial mediante Git real. Aislar configuración global y del sistema, identidad, hooks, firma, credenciales y variables de entorno. Usar fechas, ramas y rutas reproducibles. Simular colaboración con un remoto bare local y dos clones. Limpiar solo recursos creados por la prueba, incluso si falla.

Para inspecciones de solo lectura, verificar referencias, objetos del índice y bytes del directorio de trabajo antes y después. Para escrituras, comparar específicamente las rutas seleccionadas y las que deben permanecer intactas. No usar como único oráculo la misma función que se está probando.

## Casos de aceptación prioritarios

| Caso                    | Preparación y acción                                                                     | Resultado verificable                                            |
| ----------------------- | ---------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| H0 · Falta Git          | Arrancar con el motor ausente                                                            | Diagnóstico útil y ventana operativa                             |
| H1 · Sin historial      | Abrir un repositorio recién inicializado                                                 | Estado inicial válido sin tratar HEAD ausente como fallo general |
| H1 · Estado mixto       | Confirmar A, preparar B y escribir C en el mismo archivo                                 | Dos comparaciones correctas y una ruta única                     |
| H1 · Nombres difíciles  | Rutas con espacios, acentos, guion inicial, corchetes y saltos de línea donde se admitan | Identidad intacta y selección literal                            |
| H1 · Carriles           | Paginar justo antes y después de un merge                                                | Mismos padres y conexiones que en el recorrido completo          |
| H1 · Cambio de contexto | Retrasar la respuesta de A y abrir B                                                     | Ningún dato de A reemplaza la vista de B                         |
| H2 · Commit parcial     | Confirmar el índice del caso mixto                                                       | El commit contiene B y el archivo sigue en C                     |
| H2 · Versión intermedia | Cancelar la sustitución de B al preparar C desde el teclado                              | El índice conserva B y el disco conserva C                       |
| H2 · Cambio externo     | Editar en disco tras abrir una vista previa                                              | Se invalida la acción y el índice permanece intacto              |
| H2 · Error de escritura | Probar índice bloqueado y rechazo de un hook de prueba                                   | Sin borrado de bloqueos, reintento ciego ni pérdida del mensaje  |
| H3 · Divergencia        | Publicar desde dos clones con commits incompatibles                                      | Rechazo explicado y rama remota sin sobrescribir                 |
| H4 · Descarte           | Revisar un cambio unstaged y confirmarlo                                                 | Restaurar desde el índice, conservar lo preparado y rechazar una vista obsoleta |
| H4 · Hunk               | Preparar, retirar y descartar cambios separados                                          | Solo cambia el fragmento seleccionado y se rechaza la revisión externa |
| H4 · Stash              | Guardar, inspeccionar, aplicar y eliminar; probar el checkbox sin seguimiento            | Restaurar la separación staged/unstaged, conservar el stash y no limpiar archivos excluidos |
| H4 · Conflicto          | Interrumpir, reabrir, resolver, continuar o abortar merge/rebase                         | Reanudar o abortar según el estado real y conservar el commit original tras abortar |
| H4 · Commits            | Cherry-pick, revert y amend con elecciones independientes                                | Previsualizar cambios y conservar staged al cambiar solo el mensaje |
| H5 · Worktrees          | Cambiar el índice en una copia y una referencia compartida en otra                       | Índices independientes y referencias actualizadas                |

## Comprobaciones transversales

- En cada etapa, probar el flujo con teclado, tema oscuro y claro, ventana estrecha y errores recuperables. Comprobar archivos binarios, líneas largas, directorios grandes y repositorios sin permisos.
- Intentar reutilizar una sesión desde otra ventana y presentar una ruta fuera del alcance. Ambas solicitudes deben fallar antes del acceso. Probar que HTML simulado se muestra como texto y que los registros excluyen valores sensibles de prueba.
- En integración continua, incorporar formato, tipado, análisis estático, pruebas de ambos lenguajes y compilación para las plataformas objetivo conforme se habiliten. Comparar rendimiento en equipos equivalentes. No imponer límites absolutos a ejecutores de características desconocidas.
- Al corregir una regresión, conservar un caso que reproduzca el fallo anterior. Documentar limitaciones por sistema y pasos manuales restantes.
