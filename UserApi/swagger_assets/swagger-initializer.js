const MultilineQueryPlugin = (system) => {
    const React = system.React;

    const MultilineInput = (props) => {
        const value =
            props.value === null || props.value === undefined
                ? ""
                : String(props.value);

        const errors =
            props.errors && typeof props.errors.toJS === "function"
                ? props.errors.toJS()
                : props.errors || [];

        return React.createElement("textarea", {
            className:
                errors.length > 0
                    ? "ezf-query-textarea invalid"
                    : "ezf-query-textarea",

            title:
                errors.length > 0
                    ? errors.join(", ")
                    : "",

            value: value,
            disabled: props.disabled,
            required: props.required,
            rows: 8,
            spellCheck: false,
            placeholder: props.description || "",

            onChange: (event) => {
                props.onChange(event.target.value);
            },
        });
    };

    return {
        components: {
            JsonSchema_string_multiline:
                MultilineInput,
        },
    };
};

function collectDomainPluginTagInfo(openApiDocument) {
    const tagInfo = new Map();
    const paths = openApiDocument && openApiDocument.paths;

    if (!paths || typeof paths !== "object") {
        return tagInfo;
    }

    const httpMethods = new Set([
        "get", "put", "post", "delete", "options", "head", "patch", "trace",
    ]);

    Object.values(paths).forEach((pathItem) => {
        if (!pathItem || typeof pathItem !== "object") {
            return;
        }

        Object.entries(pathItem).forEach(([method, operation]) => {
            if (
                !httpMethods.has(method.toLowerCase()) ||
                !operation ||
                operation["x-ezf-plugin-kind"] !== "domain" ||
                !Array.isArray(operation.tags)
            ) {
                return;
            }

            const rawInfo = operation["x-ezf-plugin-info"];
            const pluginInfo =
                rawInfo &&
                typeof rawInfo.name === "string" &&
                typeof rawInfo.version === "string" &&
                Number.isInteger(rawInfo.endpointCount)
                    ? {
                        name: rawInfo.name,
                        version: rawInfo.version,
                        endpointCount: rawInfo.endpointCount,
                        description:
                            typeof rawInfo.description === "string" && rawInfo.description.trim().length > 0
                                ? rawInfo.description.trim()
                                : null,
                    }
                    : null;

            operation.tags.forEach((tag) => {
                if (typeof tag !== "string" || tag.trim().length === 0) {
                    return;
                }

                const normalizedTag = tag.trim();
                if (!tagInfo.has(normalizedTag)) {
                    tagInfo.set(normalizedTag, new Map());
                }

                // A tag can intentionally be shared by multiple domain plugins.
                // Keep one compact entry per plugin rather than silently overwriting it.
                if (pluginInfo) {
                    tagInfo.get(normalizedTag).set(pluginInfo.name, pluginInfo);
                }
            });
        });
    });

    return tagInfo;
}

function decorateDomainPluginTags(tagInfoByTag) {
    if (!tagInfoByTag || tagInfoByTag.size === 0) {
        return;
    }

    const root = document.getElementById("swagger-ui");
    if (!root) {
        console.warn("Could not decorate domain-plugin tags: #swagger-ui was not found.");
        return;
    }

    const findChildByClass = (parent, className) =>
        Array.from(parent.children).find((child) => child.classList.contains(className)) || null;

    const decorate = () => {
        root.querySelectorAll(".opblock-tag[data-tag], .opblock-tag").forEach((heading) => {
            const tagName = (
                heading.getAttribute("data-tag") ||
                heading.querySelector("a.nostyle span")?.textContent ||
                heading.querySelector("a")?.textContent ||
                ""
            ).trim();

            const pluginInfos = tagInfoByTag.get(tagName);
            if (!tagName || !pluginInfos) {
                return;
            }

            // Use an explicit layout wrapper instead of appending loose inline spans to
            // Swagger UI's flex-based heading. This guarantees three predictable rows:
            // title/type, technical metadata, and the optional functional description.
            let content = findChildByClass(heading, "ezf-domain-plugin-content");
            let titleRow;

            if (!content) {
                const titleLink = Array.from(heading.querySelectorAll("a.nostyle, a"))
                    .find((link) => !link.closest(".ezf-domain-plugin-content"));

                if (!titleLink) {
                    return;
                }

                content = document.createElement("div");
                content.className = "ezf-domain-plugin-content";
                titleRow = document.createElement("div");
                titleRow.className = "ezf-domain-plugin-title-row";

                content.appendChild(titleRow);
                heading.insertBefore(content, heading.firstChild);
                titleRow.appendChild(titleLink);
            } else {
                titleRow = findChildByClass(content, "ezf-domain-plugin-title-row");
                if (!titleRow) {
                    titleRow = document.createElement("div");
                    titleRow.className = "ezf-domain-plugin-title-row";
                    content.insertBefore(titleRow, content.firstChild);
                }

                // Swagger UI may recreate its tag link after a React update. Keep it
                // inside our title row without moving the expand/collapse control.
                const detachedTitleLink = Array.from(heading.querySelectorAll("a.nostyle, a"))
                    .find((link) => !content.contains(link));
                if (detachedTitleLink) {
                    titleRow.insertBefore(detachedTitleLink, titleRow.firstChild);
                }
            }

            if (!titleRow.querySelector(".ezf-domain-plugin-label")) {
                const suffix = document.createElement("span");
                suffix.className = "ezf-domain-plugin-label";
                suffix.textContent = "(domain plugin)";
                titleRow.appendChild(suffix);
            }

            if (pluginInfos.size > 0 && !content.querySelector(".ezf-domain-plugin-meta")) {
                const details = Array.from(pluginInfos.values()).map((pluginInfo) => {
                    const parts = [
                        pluginInfo.name,
                        pluginInfo.version ? `v${pluginInfo.version}` : null,
                        `${pluginInfo.endpointCount} plugin endpoints`,
                    ];
                    return parts.filter(Boolean).join(" · ");
                });

                const meta = document.createElement("div");
                meta.className = "ezf-domain-plugin-meta";
                meta.textContent = details.join(" | ");
                meta.title = "Plugin name, version and total number of declared plugin endpoints";
                content.appendChild(meta);
            }

            const descriptions = Array.from(pluginInfos.values())
                .filter((pluginInfo) => typeof pluginInfo.description === "string")
                .map((pluginInfo) => pluginInfos.size > 1
                    ? `${pluginInfo.name}: ${pluginInfo.description}`
                    : pluginInfo.description);

            if (descriptions.length > 0 && !content.querySelector(".ezf-domain-plugin-description")) {
                const description = document.createElement("div");
                description.className = "ezf-domain-plugin-description";
                description.textContent = descriptions.join(" | ");
                description.title = "Plugin summary from the plugin manifest";
                content.appendChild(description);
            }
        });
    };

    // Swagger UI renders and re-renders tag headings through React. Observe those changes
    // instead of replacing Swagger's components or changing the OpenAPI tag names.
    decorate();
    const observer = new MutationObserver(decorate);
    observer.observe(root, { childList: true, subtree: true });
}

async function loadDomainPluginTagLabels() {
    try {
        // rocket_okapi serves Swagger UI at /docs/ and redirects that route to
        // /docs/index.html. Resolve the config relative to the actual page URL rather
        // than deriving the API path from window.location.pathname.
        const configUrl = new URL("./swagger-ui-config.json", window.location.href);
        const configResponse = await fetch(configUrl.toString(), {
            headers: { Accept: "application/json" },
            credentials: "same-origin",
        });

        if (!configResponse.ok) {
            throw new Error(`Swagger UI config request failed: ${configResponse.status}`);
        }

        const config = await configResponse.json();
        const configuredOpenApiUrl =
            typeof config.url === "string" && config.url.trim().length > 0
                ? config.url
                : Array.isArray(config.urls) && typeof config.urls[0]?.url === "string"
                    ? config.urls[0].url
                    : null;

        if (!configuredOpenApiUrl) {
            throw new Error("Swagger UI config does not contain an OpenAPI URL");
        }

        const openApiUrl = new URL(configuredOpenApiUrl, window.location.href);
        const openApiResponse = await fetch(openApiUrl.toString(), {
            headers: { Accept: "application/json" },
            credentials: "same-origin",
        });

        if (!openApiResponse.ok) {
            throw new Error(`OpenAPI document request failed: ${openApiResponse.status}`);
        }

        const openApiDocument = await openApiResponse.json();
        decorateDomainPluginTags(collectDomainPluginTagInfo(openApiDocument));
    } catch (error) {
        // The Swagger UI remains fully usable if the optional visual enhancement fails.
        console.warn("Could not decorate domain-plugin tag titles:", error);
    }
}

window.onload = function () {
    window.ui = SwaggerUIBundle({
        configUrl: "./swagger-ui-config.json",
        dom_id: "#swagger-ui",
        deepLinking: true,

        presets: [
            SwaggerUIBundle.presets.apis,
            SwaggerUIStandalonePreset,
        ],

        plugins: [
            SwaggerUIBundle.plugins.DownloadUrl,
            MultilineQueryPlugin,
        ],

        layout: "StandaloneLayout",
    });

    loadDomainPluginTagLabels();
};