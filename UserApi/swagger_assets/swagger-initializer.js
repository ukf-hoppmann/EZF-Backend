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
};