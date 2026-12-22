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

H2 añade pruebas con Git real para inicializar una rama en una carpeta con archivos existentes, recordar recientes por defecto, persistir la identidad global de GitKraft, rechazar una vista previa obsoleta, retirar lo preparado conservando el disco, crear el primer commit, confirmar el índice de B mientras C permanece pendiente y conservar índice e identidad ante el rechazo de un hook. Vue comprueba la configuración global, la confirmación que muestra ambos diffs y que el borrador se mantiene ante un error. El usuario ejecutó `npm run desktop` y confirmó que la aplicación nativa funciona correctamente. Queda pendiente revisar el paquete de escritorio.

El primer filtro de H3 tiene una prueba de Vue para el atajo de búsqueda, coincidencias por autor, ausencia de resultados, aviso de páginas pendientes y retorno al grafo con foco y selección. Se revisó la vista web en Chromium con datos de demostración a 1040 × 700, 800 × 640 y 640 × 650 px. Se comprobaron ambos temas, el resaltado, la navegación por teclado, la consulta sin resultados y el salto al grafo desde la lista y desde un padre. Quedan pendientes la revisión del paquete nativo, la búsqueda completa y las pruebas de colaboración de H3.

La comprobación del paquete de macOS arm64 con Git 2.47.1 pasó por Cmd + O, selección de una subcarpeta, confirmación de la raíz, revisión de preparados y pendientes con teclado, modo lado a lado, selección del segundo padre de un merge y cambio a un repositorio vacío. Se probaron los temas claro y oscuro. Quedan pendientes el recorrido asistido completo, la ventana estrecha y las plataformas adicionales.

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
| H4 · Conflicto          | Interrumpir y reabrir merge o rebase                                                     | Reanudar o abortar según el estado real                          |
| H5 · Worktrees          | Cambiar el índice en una copia y una referencia compartida en otra                       | Índices independientes y referencias actualizadas                |

## Comprobaciones transversales

- En cada etapa, probar el flujo con teclado, tema oscuro y claro, ventana estrecha y errores recuperables. Comprobar archivos binarios, líneas largas, directorios grandes y repositorios sin permisos.
- Intentar reutilizar una sesión desde otra ventana y presentar una ruta fuera del alcance. Ambas solicitudes deben fallar antes del acceso. Probar que HTML simulado se muestra como texto y que los registros excluyen valores sensibles de prueba.
- En integración continua, incorporar formato, tipado, análisis estático, pruebas de ambos lenguajes y compilación para las plataformas objetivo conforme se habiliten. Comparar rendimiento en equipos equivalentes. No imponer límites absolutos a ejecutores de características desconocidas.
- Al corregir una regresión, conservar un caso que reproduzca el fallo anterior. Documentar limitaciones por sistema y pasos manuales restantes.
