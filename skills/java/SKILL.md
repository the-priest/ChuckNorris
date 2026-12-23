---
name: java
description: "Repair and write Java and Kotlin: Gradle and Maven, Spring Boot that won't start, versions, memory, clean modern code. Use for JVM projects and their stack traces."
license: MIT
metadata:
  title: Java, Kotlin, Spring
  group: code
  credit: Chuck
  hint: the JVM, Gradle, Maven, Spring
  files: build.gradle, build.gradle.kts, pom.xml
  errors: could not resolve all files for configuration, unsupported class file major version, application run failed, could not find or load main class
  when: java/kotlin/gradle/maven/spring boot/spring/jvm/jar/hibernate/junit + @make/@broken/project/build/doesnt start/version/error/program/run/slow/memory/app/upgrade, nullpointerexception/spring controller/spring boot/spring/hibernate/jpa/gradle/maven/junit/jvm/lombok
---

# Java and Kotlin

## Which Java?

Half of all trouble. `java -version`, `echo $JAVA_HOME`, `./gradlew --version` or `./mvnw -v`; what does the project want (`toolchain`, `sourceCompatibility`, `maven.compiler.release`)?

- "Unsupported class file major version 65": built for Java 21 (52 = 8, 55 = 11, 61 = 17, 65 = 21, 69 = 25), run with an older one, or a Gradle too old for this Java.
- Several side by side: SDKMAN, or let Gradle fetch it (`java { toolchain { languageVersion = JavaLanguageVersion.of(21) } }`).
- **Always the wrapper** (`./gradlew`, `./mvnw`), never the installed one.

## The build fails

Read from the *first* `FAILURE` or `ERROR`, with `--stacktrace` or `-e`. `./gradlew dependencies --configuration runtimeClasspath`, `dependencyInsight --dependency X`, `mvn dependency:tree -Dverbose`: who brings the wrong version? `NoSuchMethodError` and `ClassNotFoundException` while running are just that: two versions of one library. A BOM (`platform(…)`) keeps them in step. Lombok and other processors need a version that knows this Java. Company networks: proxy and certificate in `~/.gradle/gradle.properties` and the Java truststore. `--refresh-dependencies` before deleting `~/.gradle/caches`.

## Spring Boot doesn't start

The last `Caused by:` in the trace is the reason; Spring's "Description / Action" box says it in words.

- Port taken: `server.port`, or an old one still runs.
- "No qualifying bean": the class lies outside the package of the main class, an annotation is missing, or a profile isn't active.
- Two beans depend on each other: the cut is wrong; take the common part out. `@Lazy` only covers it up.
- "Failed to configure a DataSource": no address or no driver; `spring.config.import`, environment, profile: `--debug` shows what was configured and why.
- `LazyInitializationException`: load it in the query (`join fetch`, a projection), not `open-in-view`. N+1: count the statements.
- `@Transactional` and `@Async` don't work on calls within the same class.

## Good code today

Records for data, sealed interfaces with `switch` patterns, `var` where the type is obvious, `Optional` only as a return value, streams when they read well. Injection through the constructor, final fields. No `null` in collections; `List.of`. Times with `java.time`. `try` with resources. Exceptions: catch where something can be done, keep the cause. Virtual threads for much waiting. In Kotlin: no `!!`, `data class`, `sealed`, `require`, structured coroutines (no `GlobalScope`).

Tests: JUnit 5, AssertJ, Testcontainers with the real database instead of H2; slices (`@WebMvcTest`) instead of the whole application each time.

## Memory and hanging

`OutOfMemoryError`: `-XX:+HeapDumpOnOutOfMemoryError`, look at it with Eclipse MAT: who holds it? In containers `-XX:MaxRAMPercentage=75`. It hangs: `jcmd <pid> Thread.print` three times ten seconds apart. Slow: Java Flight Recorder (`jcmd <pid> JFR.start duration=60s filename=x.jfr`).

Done when `./gradlew clean build` runs through from a fresh clone and the program answers.
