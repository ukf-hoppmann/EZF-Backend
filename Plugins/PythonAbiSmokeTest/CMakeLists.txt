cmake_minimum_required(VERSION 3.20)
project(PythonAbiSmokeTest LANGUAGES CXX)

# A native adapter must export InstantiateV2 because the current PluginHost uses dynamic-library
# loading. The endpoint behavior itself is implemented in Python and embedded into this library.
find_package(Python3 3.8 COMPONENTS Development REQUIRED)

file(READ "${CMAKE_CURRENT_SOURCE_DIR}/python/plugin_impl.py" EMBEDDED_PYTHON_SOURCE)
file(MAKE_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/generated")
configure_file(
    "${CMAKE_CURRENT_SOURCE_DIR}/src/embedded_python_source.hpp.in"
    "${CMAKE_CURRENT_BINARY_DIR}/generated/embedded_python_source.hpp"
    @ONLY
)

add_library(PythonAbiSmokeTest SHARED src/plugin.cpp)
target_compile_features(PythonAbiSmokeTest PRIVATE cxx_std_17)
target_include_directories(PythonAbiSmokeTest PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/../Cpp23AbiSmokeTest/include"
    "${CMAKE_CURRENT_BINARY_DIR}/generated"
)
target_link_libraries(PythonAbiSmokeTest PRIVATE Python3::Python)
set_target_properties(PythonAbiSmokeTest PROPERTIES
    CXX_STANDARD 17
    CXX_STANDARD_REQUIRED YES
    CXX_EXTENSIONS NO
    OUTPUT_NAME "PythonAbiSmokeTest"
    POSITION_INDEPENDENT_CODE YES
)
if(NOT WIN32)
    target_compile_options(PythonAbiSmokeTest PRIVATE -Wall -Wextra -Wpedantic)
    set_target_properties(PythonAbiSmokeTest PROPERTIES CXX_VISIBILITY_PRESET hidden VISIBILITY_INLINES_HIDDEN YES)
endif()
