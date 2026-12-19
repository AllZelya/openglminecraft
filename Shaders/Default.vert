#version 330 core
layout (location = 0) in vec3 aPosition; // world-space vertex position
layout (location = 1) in vec2 aTexCoord; // atlas coordinates
layout (location = 2) in float aShade;   // face light * ambient occlusion

uniform mat4 uViewProjection;
uniform vec3 uCameraPosition;

out vec2 vTexCoord;
out float vShade;
out float vDistance;

void main()
{
	vTexCoord = aTexCoord;
	vShade = aShade;
	vDistance = length(aPosition.xz - uCameraPosition.xz);
	gl_Position = uViewProjection * vec4(aPosition, 1.0);
}
