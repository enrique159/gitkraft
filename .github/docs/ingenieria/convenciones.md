# Convenciones de implementación y revisión

[Guía principal](../../agents-instructions.md) · [Arquitectura](../arquitectura/estructura.md) · [Pruebas](pruebas.md)

## Vue y TypeScript

- Base de H0 — Vue 3, componentes de archivo único con `<script setup lang="ts">`, Composition API y modo estricto. Usar `vue-tsc` para [comprobar tipos de componentes](https://vuejs.org/guide/typescript/overview.html).
- Usar PascalCase para componentes y tipos, camelCase para valores y `use...` para composables. Mantener propiedades explícitas, eventos tipados y claves de lista estables.
- Separar presentación, estado de pantalla y acceso IPC. Derivar datos con `computed`. Reservar observadores para efectos necesarios y liberar temporizadores, eventos y tareas al cambiar su dependencia.
- Representar estados incompatibles con uniones discriminadas, por ejemplo `loading`, `ready` y `failed`. Evitar combinaciones de indicadores que permitan mostrar simultáneamente un éxito y un error para la misma solicitud.
- Extraer textos de interfaz de la lógica de negocio. Usar claves estables para traducción, formatos locales de fecha y pluralización de contadores. Centralizar variables de diseño y evitar CSS global específico de una pantalla.

## Rust

- Seguir las convenciones de Rust para nombres y visibilidad. Dar tipos propios a sesiones, referencias, identificadores de objetos y versiones cuando confundirlos pueda producir una escritura incorrecta.
- Usar `Result` y errores de dominio con contexto depurado. Evitar `unwrap`, `expect` o pánicos ante datos externos, procesos, rutas y respuestas IPC.
- Mantener rutas nativas y bytes hasta la frontera de presentación. Acotar búferes y evitar copias completas de historiales o parches al pasar entre capas.
- Separar construcción de argumentos, ejecución e interpretación del resultado. Probar cada parte sin depender de una ventana. Aplicar rustfmt y revisar advertencias de Clippy.

## Dependencias y cambios

1. Comprobar si la plataforma o una dependencia actual resuelven la necesidad. Evaluar compatibilidad de licencia, soporte en los sistemas objetivo, mantenimiento, permisos y coste transitivo.
2. Para decisiones estructurales, registrar alternativas, consecuencias y forma de validar en el [registro de decisiones](../decisiones/README.md). Evitar dos bibliotecas para el mismo cometido sin una razón medida.
3. Mantener cada cambio enfocado en un comportamiento verificable. Separar refactorizaciones generales de correcciones puntuales. Actualizar contrato, documentación y pruebas en el mismo cambio cuando corresponda.
4. En la revisión, explicar el problema, el comportamiento observable, los riesgos y cómo se probó. Aportar capturas con datos sintéticos para cambios visuales y comparativas de medición para rutas críticas.

## Documentación

Escribir en español, una responsabilidad por archivo y enlaces relativos desde el documento que lo necesita. Mantener un solo lugar para cada tabla de objetivos, plan o contrato. Distinguir requisitos, propuestas y resultados verificados. Al mover un archivo, corregir referencias entrantes y comprobar el recorrido desde `AGENTS.md`.
