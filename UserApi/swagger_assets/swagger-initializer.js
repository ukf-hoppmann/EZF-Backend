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

const CORE_TAG_DESCRIPTIONS = new Map([
    [
        "Core functionality",
        "Contains platform-level API operations that support the EZF application across all domains. These endpoints provide shared backend functionality rather than domain-specific workflows; for example, they allow the user interface to forward information to the backend.",
    ],
]);

function decorateOperationTags(tagInfoByTag, root) {
    if (!root) {
        console.warn("Could not decorate operation tags: #swagger-ui was not found.");
        return () => {};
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

            if (!tagName) {
                return;
            }

            const pluginInfos = tagInfoByTag.get(tagName);
            const coreDescription = CORE_TAG_DESCRIPTIONS.get(tagName);
            if (!pluginInfos && !coreDescription) {
                return;
            }

            // Swagger renders tag headings as a flex row. Keep the title and all
            // supplemental information in one vertical column next to the native
            // expand/collapse control. This layout is shared by core and plugin tags.
            let content = findChildByClass(heading, "ezf-tag-content");
            let titleRow;

            if (!content) {
                const titleLink = Array.from(heading.querySelectorAll("a.nostyle, a"))
                    .find((link) => !link.closest(".ezf-tag-content"));

                if (!titleLink) {
                    return;
                }

                content = document.createElement("div");
                content.className = "ezf-tag-content";
                titleRow = document.createElement("div");
                titleRow.className = "ezf-tag-title-row";

                content.appendChild(titleRow);
                heading.insertBefore(content, heading.firstChild);
                titleRow.appendChild(titleLink);
            } else {
                titleRow = findChildByClass(content, "ezf-tag-title-row");
                if (!titleRow) {
                    titleRow = document.createElement("div");
                    titleRow.className = "ezf-tag-title-row";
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

            if (pluginInfos && !titleRow.querySelector(".ezf-domain-plugin-label")) {
                const suffix = document.createElement("span");
                suffix.className = "ezf-domain-plugin-label";
                suffix.textContent = "(domain plugin)";
                titleRow.appendChild(suffix);
            }

            if (pluginInfos && pluginInfos.size > 0) {
                const details = Array.from(pluginInfos.values()).map((pluginInfo) => {
                    const parts = [
                        pluginInfo.name,
                        pluginInfo.version ? `v${pluginInfo.version}` : null,
                        `${pluginInfo.endpointCount} plugin endpoints`,
                    ];
                    return parts.filter(Boolean).join(" · ");
                });

                let meta = content.querySelector(".ezf-domain-plugin-meta");
                if (!meta) {
                    meta = document.createElement("div");
                    meta.className = "ezf-domain-plugin-meta";
                    content.appendChild(meta);
                }
                const metaText = details.join(" | ");
                if (meta.textContent !== metaText) {
                    meta.textContent = metaText;
                }
                meta.title = "Plugin name, version and total number of declared plugin endpoints";
            }

            const descriptions = pluginInfos
                ? Array.from(pluginInfos.values())
                    .filter((pluginInfo) => typeof pluginInfo.description === "string")
                    .map((pluginInfo) => pluginInfos.size > 1
                        ? `${pluginInfo.name}: ${pluginInfo.description}`
                        : pluginInfo.description)
                : [];
            const descriptionText = coreDescription || descriptions.join(" | ");

            if (descriptionText) {
                let description = content.querySelector(".ezf-tag-description");
                if (!description) {
                    description = document.createElement("div");
                    description.className = "ezf-tag-description";
                    content.appendChild(description);
                }
                if (description.textContent !== descriptionText) {
                    description.textContent = descriptionText;
                }
                description.title = coreDescription
                    ? "Description of the shared core functionality"
                    : "Plugin summary from the plugin manifest";
            }
        });
    };

    // Swagger UI renders and re-renders tag headings through React. Observe those
    // changes instead of replacing Swagger's components or changing the OpenAPI tag names.
    decorate();
    const observer = new MutationObserver(decorate);
    observer.observe(root, { childList: true, subtree: true });
    return decorate;
}

async function loadDomainPluginTagLabels() {
    const tagInfoByTag = new Map();
    const root = document.getElementById("swagger-ui");
    const refreshTagDecorations = decorateOperationTags(tagInfoByTag, root);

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
        collectDomainPluginTagInfo(openApiDocument).forEach((pluginInfos, tagName) => {
            tagInfoByTag.set(tagName, pluginInfos);
        });
        refreshTagDecorations();
    } catch (error) {
        // The Swagger UI remains fully usable if the optional visual enhancement fails.
        console.warn("Could not load domain-plugin tag metadata:", error);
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