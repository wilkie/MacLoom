# The probes, built by Retro68 (scripts/oracle/build-probes.mjs runs this in
# its Docker image). Each probe is <name>.c, with <name>.r for its resources
# where it has any; each becomes <name>.bin, a MacBinary application.
cmake_minimum_required(VERSION 3.10)
project(MacLoomProbes C)

set(CMAKE_C_FLAGS "${CMAKE_C_FLAGS} -Os -Wall -Wno-unused-function")

if(NOT PROBES)
  file(GLOB sources RELATIVE ${CMAKE_CURRENT_SOURCE_DIR} ${CMAKE_CURRENT_SOURCE_DIR}/*.c)
  string(REPLACE ".c" "" PROBES "${sources}")
endif()

foreach(probe ${PROBES})
  set(files ${probe}.c)
  if(EXISTS ${CMAKE_CURRENT_SOURCE_DIR}/${probe}.r)
    list(APPEND files ${probe}.r)
  endif()
  add_application(${probe} ${files})
endforeach()
