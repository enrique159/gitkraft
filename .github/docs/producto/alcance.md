# Visión y alcance

[Guía principal](../../agents-instructions.md) · [Plan de entregas](hitos.md)

GitKraft debe servir tanto a quien prepara su primer commit como a quien revisa ramas divergentes en un repositorio grande. La vista inicial debe responder a tres preguntas sin abrir un menú. ¿En qué repositorio y rama estoy? ¿Qué ha cambiado? ¿Qué incluiría el próximo commit?

## Principios de producto

- **Estado verificable.** Cada contador, marca y acción corresponde a un dato de Git. Distinguir información desconocida, desactualizada y vacía.
- **Control local.** Leer y modificar objetos locales sin depender de servicios de GitKraft. El usuario decide cuándo contactar con un remoto.
- **Complejidad progresiva.** Mostrar primero el siguiente paso habitual. Dejar a mano las opciones avanzadas con una explicación de sus consecuencias.
- **Economía de recursos.** Priorizar la vista activa y el contenido visible. Un repositorio abierto e inactivo no justifica consultas periódicas.
- **Recuperación.** Tras un fallo, conservar selección, borradores y trabajo en disco. Informar de lo que alcanzó a cambiar y ofrecer una acción concreta.

## Mapa funcional

La columna de entrega indica la primera fase prevista para cada capacidad. Las funciones posteriores amplían el flujo sin condicionar su primera entrega.

| Área | Primera capacidad | Ampliaciones previstas |
| --- | --- | --- |
| Repositorios | H1 · Abrir una carpeta local y cambiar de repositorio | H2 · Inicializar y gestionar recientes. H3 · Clonar |
| Cambios | H1 · Estado y diff por archivo | H2 · Preparar y retirar archivos. H4 · Selección por fragmentos y descarte explícito |
| Historial | H1 · Grafo paginado y detalles de un commit | H3 · Buscar, filtrar y comparar revisiones. H5 · Historial de archivo y autoría por línea |
| Commits | H2 · Revisar el índice y crear un commit | H4 · Revertir, enmendar y aplicar commits seleccionados |
| Referencias | H1 · Consultar rama actual y referencias | H3 · Crear, cambiar, renombrar y eliminar ramas, gestionar etiquetas y seguimiento |
| Remotos | H3 · Configurar remotos, obtener cambios, integrar avances directos y publicar ramas o una etiqueta elegida | H4 · Integrar ramas divergentes de forma guiada |
| Integración | H1 · Identificar conflictos y operaciones pendientes | H4 · Merge, rebase, resolución visual, continuación y aborto |
| Trabajo temporal y recuperación | H4 · Guardar, inspeccionar y aplicar un stash | H5 · Reflog, rescate en rama nueva, reset guiado y worktrees |
| Preferencias | H1 · Tema del sistema y navegación por teclado | H2 · Identidad global de GitKraft y recientes por defecto. H5 · Atajos configurables |

## Límites

- Producto de escritorio. macOS, Windows y Linux son plataformas objetivo propuestas. Registrar soporte por plataforma solo después de probar los paquetes correspondientes.
- Se parte de repositorios con directorio de trabajo. Detectar repositorios bare e indicar la limitación. Reconocer submódulos y archivos LFS sin asumir que su administración avanzada está disponible. H5 permite crear, abrir y retirar worktrees limpios.
- Quedan fuera del primer ciclo un editor de código completo, una terminal integrada, cuentas propias, sincronización en la nube, clientes de incidencias o pull requests específicos de proveedor, y versiones móviles o web.
- No instalar herramientas, editar la configuración global de Git ni ejecutar tareas remotas por sorpresa. Una integración adicional debe justificar su coste, consentimiento y comportamiento sin red.

## Cómo evaluar la experiencia

Probar con personas que conozcan distintos niveles de Git. Pedirles que identifiquen la rama actual, anticipen qué se incluirá en un commit y expliquen qué ocurrirá al integrar una rama. Registrar errores de interpretación, pasos y bloqueos. Contrastar estas observaciones con las [mediciones técnicas](../ingenieria/rendimiento.md).
