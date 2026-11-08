# OpenAPI

Every command that takes a format reads an OpenAPI description as a Markdown reference page.  
The description is YAML or JSON, in OpenAPI 3.0 or 3.1, or in Swagger 2.0.  
A page of a site names the format with `format = "openapi"`.

```
[[page]]
src = "api/pets.yaml"
format = "openapi"
title = "Pets API"
section = "api"
```

A YAML or a JSON file is not a format of its own.  
These names need no `format`:

- `openapi.yaml`, `openapi.yml` and `openapi.json`
- `swagger.json`
- a name that ends with `.openapi.yaml`, `.openapi.yml` or `.openapi.json`

Each example has 3 tabs:

- `Source`: the description
- `Markdown`: the conversion
- `Result`: the page

## From an address

An OpenAPI description can be at an address.  
The names above give the format there too.  
See [from an address](../01-commands/03-convert.md#from-an-address) for the commands and the limits.

## The head of the page

| In the description           | In the Markdown                   |
| ---------------------------- | --------------------------------- |
| `info.title`                 | the title of the page             |
| `info.version` and `openapi` | one line                          |
| `info.description`           | Markdown after the title          |
| `info.license`               | a link                            |
| each server                  | a list item, with its description |

<!-- site: widget tabs id=openapi-head-example frame=Result -->

### Source

```yaml
openapi: 3.0.3
info:
  title: Shop
  version: 2.1.0
  description: The orders of a shop.
  license:
    name: MIT
    url: https://opensource.org/license/mit
servers:
  - url: https://api.example.com/v2
    description: Production
  - url: https://staging.example.com/v2
paths: {}
```

### Markdown

```markdown
# Shop

Version 2.1.0, OpenAPI 3.0.3.

The orders of a shop.

License: [MIT](https://opensource.org/license/mit).

## Servers

- `https://api.example.com/v2`: Production
- `https://staging.example.com/v2`
```

### Result

#### Shop

Version 2.1.0, OpenAPI 3.0.3.

The orders of a shop.

License: [MIT](https://opensource.org/license/mit).

##### Servers

- `https://api.example.com/v2`: Production
- `https://staging.example.com/v2`

<!-- site: end -->

## Operations

| In the description           | In the Markdown                                 |
| ---------------------------- | ----------------------------------------------- |
| a tag                        | a section, in the order of the `tags`           |
| an operation with no tag     | a section named `Operations`                    |
| a method and a path          | a heading                                       |
| `summary`                    | a line in bold under it                         |
| `deprecated`                 | a warning                                       |
| a parameter of a path        | a parameter of each of its operations           |
| a parameter of an operation  | replaces the one of its path with the same name |
| a parameter that is a `$ref` | read                                            |

<!-- site: widget tabs id=openapi-operations-example frame=Result -->

### Source

```yaml
openapi: 3.0.3
info:
  title: Shop
  version: 2.1.0
tags:
  - name: orders
    description: Everything about orders.
paths:
  /orders/{id}:
    parameters:
      - name: id
        in: path
        required: true
        schema:
          type: integer
    get:
      tags: [orders]
      summary: Find an order
      parameters:
        - name: expand
          in: query
          description: What to add to the answer.
          schema:
            type: string
            enum: [customer, items]
            default: items
      responses:
        '200':
          description: The order.
          content:
            application/json:
              schema:
                type: object
        '404':
          description: No such order.
    delete:
      tags: [orders]
      summary: Cancel an order
      deprecated: true
      responses:
        '204':
          description: Cancelled.
```

### Markdown

```markdown
# Shop

Version 2.1.0, OpenAPI 3.0.3.

## orders

Everything about orders.

### `GET /orders/{id}`

**Find an order**

**Parameters**

| Name | In | Type | Required | Description |
| --- | --- | --- | --- | --- |
| `id` | path | `integer` | yes |  |
| `expand` | query | `string` | no | What to add to the answer. One of `customer`, `items`. Default `items`. |

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `200` | The order. | `application/json`: `object` |
| `404` | No such order. |  |

### `DELETE /orders/{id}`

**Cancel an order**

> [!WARNING]
> deprecated

**Parameters**

| Name | In | Type | Required | Description |
| --- | --- | --- | --- | --- |
| `id` | path | `integer` | yes |  |

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `204` | Cancelled. |  |
```

### Result

#### Shop

Version 2.1.0, OpenAPI 3.0.3.

##### orders

Everything about orders.

###### `GET /orders/{id}`

**Find an order**

**Parameters**

| Name | In | Type | Required | Description |
| --- | --- | --- | --- | --- |
| `id` | path | `integer` | yes |  |
| `expand` | query | `string` | no | What to add to the answer. One of `customer`, `items`. Default `items`. |

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `200` | The order. | `application/json`: `object` |
| `404` | No such order. |  |

###### `DELETE /orders/{id}`

**Cancel an order**

> [!WARNING]
> deprecated

**Parameters**

| Name | In | Type | Required | Description |
| --- | --- | --- | --- | --- |
| `id` | path | `integer` | yes |  |

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `204` | Cancelled. |  |

<!-- site: end -->

## Bodies and examples

| In the description | In the Markdown                          |
| ------------------ | ---------------------------------------- |
| `requestBody`      | its content type and its schema          |
| a response         | a row of a table, with its content types |
| an example         | a code block                             |

<!-- site: widget tabs id=openapi-bodies-example frame=Result -->

### Source

```yaml
openapi: 3.0.3
info:
  title: Shop
  version: 2.1.0
paths:
  /orders:
    post:
      summary: Place an order
      requestBody:
        required: true
        description: The order to place.
        content:
          application/json:
            schema:
              type: object
            example:
              customer: ada
              items: [1, 2]
      responses:
        '201':
          description: Placed.
          content:
            application/json:
              schema:
                type: object
              example:
                id: 7
                status: placed
```

### Markdown

````markdown
# Shop

Version 2.1.0, OpenAPI 3.0.3.

## Operations

### `POST /orders`

**Place an order**

**Request body** (required)

The order to place.

`application/json`: `object`

Request, example (`application/json`):

```json
{
  "customer": "ada",
  "items": [
    1,
    2
  ]
}
```

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `201` | Placed. | `application/json`: `object` |

Response `201`, example (`application/json`):

```json
{
  "id": 7,
  "status": "placed"
}
```
````

### Result

#### Shop

Version 2.1.0, OpenAPI 3.0.3.

##### Operations

###### `POST /orders`

**Place an order**

**Request body** (required)

The order to place.

`application/json`: `object`

Request, example (`application/json`):

```json
{
  "customer": "ada",
  "items": [
    1,
    2
  ]
}
```

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `201` | Placed. | `application/json`: `object` |

Response `201`, example (`application/json`):

```json
{
  "id": 7,
  "status": "placed"
}
```

<!-- site: end -->

## Schemas

| In the description                  | In the Markdown                          |
| ----------------------------------- | ---------------------------------------- |
| a schema of `components`            | a heading with a table of its properties |
| a property that is an inline object | rows with dotted names                   |
| a `$ref` to a schema                | a link to its heading                    |
| `allOf`                             | the properties of its parts              |
| `oneOf`, `anyOf`                    | its parts, listed                        |
| a schema that is not an object      | its type on one line                     |

<!-- site: widget tabs id=openapi-schemas-example frame=Result -->

### Source

```yaml
openapi: 3.0.3
info:
  title: Shop
  version: 2.1.0
paths: {}
components:
  schemas:
    Order:
      type: object
      description: An order of a customer.
      required: [id, status]
      properties:
        id:
          type: integer
          format: int64
        status:
          type: string
          enum: [placed, paid, shipped]
          default: placed
        address:
          type: object
          properties:
            street:
              type: string
            city:
              type: string
        items:
          type: array
          items:
            $ref: '#/components/schemas/Item'
    Item:
      type: object
      properties:
        sku:
          type: string
        quantity:
          type: integer
          description: How many.
    Payment:
      oneOf:
        - $ref: '#/components/schemas/Card'
        - $ref: '#/components/schemas/Transfer'
    Card:
      type: object
    Transfer:
      type: object
    Quantity:
      type: integer
      minimum: 1
```

### Markdown

```markdown
# Shop

Version 2.1.0, OpenAPI 3.0.3.

## Schemas

### Order

An order of a customer.

| Property | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | `integer` (int64) | yes |  |
| `status` | `string` | yes | One of `placed`, `paid`, `shipped`. Default `placed`. |
| `address` | `object` | no |  |
| `address.street` | `string` | no |  |
| `address.city` | `string` | no |  |
| `items` | array of [Item](#item) | no |  |

### Item

| Property | Type | Required | Description |
| --- | --- | --- | --- |
| `sku` | `string` | no |  |
| `quantity` | `integer` | no | How many. |

### Payment

Type: one of [Card](#card), [Transfer](#transfer).

### Card

Type: `object`.

### Transfer

Type: `object`.

### Quantity

Type: `integer`. Minimum `1`.
```

### Result

#### Shop

Version 2.1.0, OpenAPI 3.0.3.

##### Schemas

###### Order

An order of a customer.

| Property | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | `integer` (int64) | yes |  |
| `status` | `string` | yes | One of `placed`, `paid`, `shipped`. Default `placed`. |
| `address` | `object` | no |  |
| `address.street` | `string` | no |  |
| `address.city` | `string` | no |  |
| `items` | array of [Item](#item) | no |  |

###### Item

| Property | Type | Required | Description |
| --- | --- | --- | --- |
| `sku` | `string` | no |  |
| `quantity` | `integer` | no | How many. |

###### Payment

Type: one of [Card](#card), [Transfer](#transfer).

###### Card

Type: `object`.

###### Transfer

Type: `object`.

###### Quantity

Type: `integer`. Minimum `1`.

<!-- site: end -->

## Security

| In the description                | In the Markdown |
| --------------------------------- | --------------- |
| `securitySchemes` of `components` | a table         |

<!-- site: widget tabs id=openapi-security-example frame=Result -->

### Source

```yaml
openapi: 3.0.3
info:
  title: Shop
  version: 2.1.0
paths: {}
components:
  securitySchemes:
    key:
      type: apiKey
      in: header
      name: X-Api-Key
    token:
      type: http
      scheme: bearer
      bearerFormat: JWT
      description: A token of the account.
```

### Markdown

```markdown
# Shop

Version 2.1.0, OpenAPI 3.0.3.

## Security

| Name | Type | Details |
| --- | --- | --- |
| `key` | apiKey | in `header`, name `X-Api-Key` |
| `token` | http | scheme `bearer`, bearerFormat `JWT`, A token of the account. |
```

### Result

#### Shop

Version 2.1.0, OpenAPI 3.0.3.

##### Security

| Name | Type | Details |
| --- | --- | --- |
| `key` | apiKey | in `header`, name `X-Api-Key` |
| `token` | http | scheme `bearer`, bearerFormat `JWT`, A token of the account. |

<!-- site: end -->

## Swagger 2.0

| In the description            | In the Markdown              |
| ----------------------------- | ---------------------------- |
| the type of a parameter       | read where Swagger writes it |
| the schema of a response      | read where Swagger writes it |
| `definitions`                 | the schemas                  |
| `host`, `basePath`, `schemes` | the servers                  |

<!-- site: widget tabs id=openapi-swagger-example frame=Result -->

### Source

```yaml
swagger: "2.0"
info:
  title: Old
  version: "1"
paths:
  /pets:
    get:
      tags: [pets]
      summary: List the pets
      parameters:
        - name: limit
          in: query
          type: integer
      responses:
        "200":
          description: The pets.
          schema:
            type: array
            items:
              type: string
```

### Markdown

```markdown
# Old

Version 1, Swagger 2.0.

## pets

### `GET /pets`

**List the pets**

**Parameters**

| Name | In | Type | Required | Description |
| --- | --- | --- | --- | --- |
| `limit` | query | `integer` | no |  |

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `200` | The pets. | array of `string` |
```

### Result

#### Old

Version 1, Swagger 2.0.

##### pets

###### `GET /pets`

**List the pets**

**Parameters**

| Name | In | Type | Required | Description |
| --- | --- | --- | --- | --- |
| `limit` | query | `integer` | no |  |

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `200` | The pets. | array of `string` |

<!-- site: end -->

## Widgets

| In the description                                      | Widget  |
| ------------------------------------------------------- | ------- |
| 2 examples or more of a body, or of the responses       | `tabs`  |
| a long table                                            | `table` |

A tab is named by its content type or by its response code.  
See [what a conversion picks](../04-widgets/01-widgets.md#what-a-conversion-picks).

<!-- site: widget tabs id=openapi-tabs-widgets -->

### Source

```yaml
openapi: 3.0.3
info: {title: Shop, version: "1"}
paths:
  /orders:
    post:
      summary: Place an order
      requestBody:
        content:
          application/json:
            schema: {type: object}
            example: {customer: ada}
          application/xml:
            schema: {type: object}
            example: "<order/>"
      responses:
        '201':
          description: Placed.
          content:
            application/json:
              schema: {type: object}
              example: {id: 7}
        '409':
          description: Conflict.
          content:
            application/json:
              schema: {type: object}
              example: {error: busy}
```

### Markdown

````markdown
# Shop

Version 1, OpenAPI 3.0.3.

## Operations

### `POST /orders`

**Place an order**

**Request body**

`application/json`: `object`

`application/xml`: `object`

Request, examples:

<!-- site: widget tabs -->

#### application/json

```json
{
  "customer": "ada"
}
```

#### application/xml

```text
<order/>
```

<!-- site: end -->

**Responses**

| Code | Description | Content |
| --- | --- | --- |
| `201` | Placed. | `application/json`: `object` |
| `409` | Conflict. | `application/json`: `object` |

Responses, examples:

<!-- site: widget tabs -->

#### 201

```json
{
  "id": 7
}
```

#### 409

```json
{
  "error": "busy"
}
```

<!-- site: end -->
````

<!-- site: end -->

<!-- site: widget tabs id=openapi-table-widgets -->

### Source

```yaml
openapi: 3.0.3
info: {title: Shop, version: "1"}
paths: {}
components:
  schemas:
    Item:
      type: object
      properties:
        field1: {type: string}
        field2: {type: string}
        field3: {type: string}
        field4: {type: string}
        field5: {type: string}
        field6: {type: string}
        field7: {type: string}
        field8: {type: string}
        field9: {type: string}
        field10: {type: string}
        field11: {type: string}
```

### Markdown

```markdown
# Shop

Version 1, OpenAPI 3.0.3.

## Schemas

### Item

<!-- site: widget table -->

| Property | Type | Required | Description |
| --- | --- | --- | --- |
| `field1` | `string` | no |  |
| `field2` | `string` | no |  |
| `field3` | `string` | no |  |
| `field4` | `string` | no |  |
| `field5` | `string` | no |  |
| `field6` | `string` | no |  |
| `field7` | `string` | no |  |
| `field8` | `string` | no |  |
| `field9` | `string` | no |  |
| `field10` | `string` | no |  |
| `field11` | `string` | no |  |

<!-- site: end -->
```

<!-- site: end -->

## Left out

- `externalDocs`, `links`, `callbacks` and `webhooks`
- the `xml` of a schema

## Limitations

| In the description                      | What the conversion does                    |
| --------------------------------------- | ------------------------------------------- |
| a reference to another file             | the reference as text                       |
| a deeply nested object                  | its deepest properties are not listed       |
| a string example that reads as a number | written as a number                         |
| a text that is not OpenAPI              | a code block                                |

The conversion does not check the description.  
A description that breaks the specification can give a short page.
