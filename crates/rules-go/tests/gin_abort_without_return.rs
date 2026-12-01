mod common;

use common::example;

#[test]
fn gin_abort_without_return() {
    example(
        "gin-abort-without-return",
        r#"package p

import (
	"net/http"

	"github.com/gin-gonic/gin"
)

func get(c *gin.Context) {
	id := c.Param("id")
	if id == "" {
		c.AbortWithStatusJSON(http.StatusBadRequest, gin.H{"error": "no id"}) // want "the handler goes on after `AbortWithStatusJSON`"
	}
	c.JSON(http.StatusOK, gin.H{"id": id})
}

func fine(c *gin.Context) {
	if c.Param("id") == "" {
		c.AbortWithStatus(http.StatusBadRequest)
		return
	}
	if c.Query("q") == "" {
		c.AbortWithStatus(http.StatusBadRequest)
	}
	return
}

func middleware(c *gin.Context) {
	if c.GetHeader("X-Token") == "" {
		c.AbortWithStatus(http.StatusUnauthorized)
	}
	c.Next()
}

type ctx struct{}

func (ctx) AbortWithStatus(int) {}
func (ctx) Done()               {}

func other(c ctx, ok bool) {
	if !ok {
		c.AbortWithStatus(http.StatusBadRequest)
	}
	c.Done()
}
"#,
    );
}
