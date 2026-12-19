#version 330 core
in vec2 vTexCoord;
in float vShade;
in float vDistance;

uniform sampler2D uTexture;
uniform vec3 uFogColor;
uniform float uFogStart;
uniform float uFogEnd;
uniform float uAlphaCutoff;

out vec4 FragColor;

void main()
{
	vec4 color = texture(uTexture, vTexCoord);
	if (color.a < uAlphaCutoff)
		discard;

	vec3 rgb = color.rgb * vShade;
	float fog = clamp((vDistance - uFogStart) / (uFogEnd - uFogStart), 0.0, 1.0);
	FragColor = vec4(mix(rgb, uFogColor, fog), color.a);
}
