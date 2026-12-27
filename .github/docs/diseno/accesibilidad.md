# Accesibilidad y teclado

[Guía principal](../../agents-instructions.md) · [Interfaz](interfaz.md)

## Recorrido sin ratón

- Permitir abrir un repositorio, elegir una vista, revisar archivos, preparar, escribir y confirmar usando solo teclado. Ofrecer un menú visible para descubrir las acciones.
- El botón de navegación lateral anuncia si la va a contraer o expandir. Al contraerla, cada vista conserva su nombre accesible y el foco sigue en el control activado.
- El divisor entre la lista de cambios y las diferencias usa el patrón de separador vertical enfocable. Las flechas izquierda y derecha ajustan el ancho; Inicio y Fin llevan a los límites disponibles. Mantener visible el foco.
- Usar controles nativos cuando sea posible. Agrupar la navegación por paneles. En listas con una selección activa, un único punto de tabulación y flechas para desplazarse evitan recorrer miles de filas con Tab.
- Distinguir foco y selección. En listas virtualizadas, mantener montado el elemento activo o trasladar el foco antes de reciclarlo. Al retirar un archivo, seleccionar el siguiente elemento válido y anunciar el cambio.
- Al abrir un diálogo, identificar su título y descripción, contener el foco y devolverlo al activador al cerrar. Si el activador desapareció, elegir el control más próximo del mismo contexto.

## Atajos propuestos

| Intención | Teclas | Condición |
| --- | --- | --- |
| Abrir repositorio | Cmd/Ctrl + O | Ventana principal |
| Buscar en la vista | Cmd/Ctrl + F | El foco pasa al filtro del panel activo |
| Recorrer filas | ↑ / ↓ | Lista o grafo con foco |
| Abrir detalle | Intro | Fila seleccionada |
| Preparar o retirar | Espacio | Fila de cambios con acción visible y las mismas comprobaciones que el botón |
| Confirmar el índice | Cmd/Ctrl + Intro | Editor de mensaje válido y resumen visible |
| Cerrar capa superior | Esc | Nunca aborta por sí solo una operación Git |

Cmd corresponde a macOS y Ctrl a Windows y Linux. Revisar conflictos con menús nativos y tecnologías de asistencia. No interceptar escritura, composición de texto ni atajos de edición. Mostrar las combinaciones efectivas de la plataforma.

GitKraft guarda tres atajos editables en preferencias locales: abrir repositorio, buscar en historial y confirmar el índice. La captura requiere Mod, permite Shift y Alt, y ofrece letras, números, Espacio e Intro. Rust valida la combinación y rechaza duplicados. Al cerrar Configuración, el foco vuelve al botón que la abrió; mientras se captura una combinación, el atajo global no se ejecuta.

## Revisión visual y asistida

- Como objetivo de diseño, seguir [WCAG 2.2](https://www.w3.org/TR/WCAG22/) en lo aplicable. Buscar contraste mínimo de 4,5 a 1 en texto normal y de 3 a 1 en indicadores visuales esenciales. Verificar temas claro y oscuro, alto contraste y zoom al 200 %.
- Etiquetar botones de icono, cabeceras, grupos y contadores. Anunciar una operación terminada o un error mediante una región de estado, sin leer cada actualización del progreso.
- Exponer padres y ramas en texto en el grafo. En el diff, anunciar lado, número de línea y tipo de cambio. Mantener un modo unificado legible en orden lineal.
- Probar el flujo de commit y un error recuperable con VoiceOver, NVDA u Orca según la plataforma. Registrar lector, sistema, recorrido y defectos observados. No declarar conformidad sin evaluación.
